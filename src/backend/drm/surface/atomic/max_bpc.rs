// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The bits per component of the connectors of a surface
//!
//! A display that can take more than 8 bits is not always sent them: the driver picks a number of bits
//! below `max bpc` of the connector, and may choose 8 plus dithering. A caller that needs 10 bits (HDR with
//! PQ, for one) asks for them here. Nothing is asked of the kernel while no number was ever asked for.
//!
//! - **Cloned outputs:** a connector of the surface that does not have the property is left as it is. If none
//!   has it, the request is refused.
//! - **The value before:** the first time a connector is forced, its value is kept. Asking for `None`, or
//!   taking the connector out of the surface, gives it back, brought into the range that the property
//!   accepts at that moment (the display of a connector may have been changed). The kept value is dropped
//!   with the connector.
//! - **The range:** it is the one of the property of each connector, and the test commit is what tells if the
//!   kernel takes the value.

use std::io;

use super::max_bpc_props::{
    BpcError, ConnectorBpc, MAX_BPC, Step, forced, forget_except, gives_back_removed, range_of, restored,
    step, value_of,
};
use super::*;

impl AtomicDrmSurface {
    /// The property `max bpc` of each of `connectors`, with the range it accepts now, in order of handle
    fn max_bpc_facts<'c>(
        &self,
        mapping: &PropMapping,
        connectors: impl IntoIterator<Item = &'c connector::Handle>,
    ) -> Result<Vec<ConnectorBpc>, Error> {
        let mut facts = connectors
            .into_iter()
            .map(|&conn| {
                let Ok(prop) = mapping.conn_prop_handle(conn, MAX_BPC) else {
                    return Ok(ConnectorBpc { conn, prop: None });
                };
                let info = self.fd.get_property(prop).map_err(|source| {
                    Error::Access(AccessError {
                        errmsg: "Error querying the max bpc property",
                        dev: self.fd.dev_path(),
                        source,
                    })
                })?;
                Ok(ConnectorBpc {
                    conn,
                    prop: range_of(&info.value_type()).map(|range| (prop, range)),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        facts.sort_by_key(|facts| u32::from(facts.conn));
        Ok(facts)
    }

    fn bpc_error(&self, error: BpcError, connectors: &HashSet<connector::Handle>) -> Error {
        match error {
            BpcError::NoConnectorHasIt => Error::UnknownProperty {
                handle: connectors
                    .iter()
                    .min_by_key(|conn| u32::from(**conn))
                    .map_or(self.crtc.into(), |conn| (*conn).into()),
                name: MAX_BPC,
            },
            BpcError::OutOfRange { conn, bpc, range } => Error::Access(AccessError {
                errmsg: "Failed to force the bits per component of a connector",
                dev: self.fd.dev_path(),
                source: io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{bpc} is not in {}..={} for {conn:?}", range.0, range.1),
                ),
            }),
        }
    }

    /// Puts what the connectors need for the bits of `pending` into `req`
    ///
    /// With `pending` the connectors are forced to it. With none, if there was one in `current`, they get their
    /// original value back; so do the `removed` ones, which leave the surface.
    pub(super) fn add_max_bpc(
        &self,
        req: &mut AtomicRequest<'_>,
        connectors: &HashSet<connector::Handle>,
        removed: &[connector::Handle],
        pending: Option<u8>,
        current: Option<u8>,
    ) -> Result<(), Error> {
        let mut writes = Vec::new();
        match step(pending, current) {
            Step::Force(bpc) => {
                let facts = self.max_bpc_facts(req.mapping, connectors)?;
                writes.extend(forced(&facts, bpc).map_err(|error| self.bpc_error(error, connectors))?);
            }
            Step::Restore => {
                let facts = self.max_bpc_facts(req.mapping, connectors)?;
                writes.extend(restored(&facts, &self.max_bpc_originals.lock().unwrap()));
            }
            Step::Keep => {}
        }
        if gives_back_removed(current, removed) {
            let facts = self.max_bpc_facts(req.mapping, removed)?;
            writes.extend(restored(&facts, &self.max_bpc_originals.lock().unwrap()));
        }
        for (conn, prop, value) in writes {
            req.request
                .add_property(conn, prop, property::Value::UnsignedRange(value));
        }
        Ok(())
    }

    /// Keeps the value that each of `connectors` has now, unless a value is kept already
    ///
    /// It is called before a commit that forces the bits, so that what is kept is what the connector had
    /// before it was forced.
    pub(super) fn remember_max_bpc(&self, connectors: &HashSet<connector::Handle>) -> Result<(), Error> {
        let mapping = self.prop_mapping.read().unwrap();
        let facts = self.max_bpc_facts(&mapping, connectors)?;
        let mut originals = self.max_bpc_originals.lock().unwrap();
        for ConnectorBpc { conn, prop } in facts {
            let Some((prop, _)) = prop else { continue };
            if originals.contains_key(&conn) {
                continue;
            }
            let values = self.fd.get_properties(conn).map_err(|source| {
                Error::Access(AccessError {
                    errmsg: "Error querying the properties of a connector",
                    dev: self.fd.dev_path(),
                    source,
                })
            })?;
            if let Some(value) = value_of(values, prop) {
                originals.insert(conn, value);
            }
        }
        Ok(())
    }

    /// Forgets the value kept of the connectors that are not in `keep`
    pub(super) fn forget_max_bpc_except(&self, keep: &HashSet<connector::Handle>) {
        forget_except(&mut self.max_bpc_originals.lock().unwrap(), keep);
    }

    /// The number of bits that the next commit forces, `None` when it does not
    pub fn max_bpc(&self) -> Option<u8> {
        self.pending.read().unwrap().max_bpc
    }

    /// Asks for a number of bits per component to be forced on the connectors of the surface, or for them to
    /// be left as they were with `None`, from the next commit on
    ///
    /// The change needs a modeset, so [`AtomicDrmSurface::commit_pending`] becomes `true`. The request is tested
    /// first: if the kernel refuses it, or a connector does not accept the value, nothing changes.
    pub fn use_max_bpc(&self, bpc: Option<u8>) -> Result<(), Error> {
        let current = self.state.read().unwrap();
        let mut pending = self.pending.write().unwrap();
        if pending.max_bpc == bpc {
            return Ok(());
        }

        let mut wanted = pending.clone();
        wanted.max_bpc = bpc;
        self.test_wanted(&current, &wanted)?;

        pending.max_bpc = bpc;
        Ok(())
    }
}
