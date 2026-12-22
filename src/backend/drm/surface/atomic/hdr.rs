// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! HDR output of the connectors of a surface
//!
//! The metadata and the colorspace are properties of the connector, set in the commits that may change
//! the mode. Nothing here is asked of the kernel while no HDR output was ever asked for.

use super::hdr_props::{COLORSPACE, METADATA, default_properties, find_value, hdr_properties};
use super::*;
use crate::backend::drm::hdr::{ColorspaceMode, HdrCapabilities};

/// The blob of the metadata of a request: it is destroyed once the request is done with it
pub(super) struct HdrBlob<'a> {
    fd: &'a DrmDeviceInternal,
    value: property::Value<'static>,
}

impl Drop for HdrBlob<'_> {
    fn drop(&mut self) {
        if let Err(err) = self.fd.destroy_property_blob(self.value.into()) {
            warn!("Failed to destroy the HDR metadata property blob: {}", err);
        }
    }
}

impl AtomicDrmSurface {
    /// Puts what the connectors need for the HDR output of `pending` into `req`
    ///
    /// When there is none now, but there was in `current`, the connectors are put back to the defaults.
    /// The blob that is returned has to outlive the commit of `req`.
    pub(super) fn add_hdr(
        &self,
        req: &mut AtomicRequest<'_>,
        connectors: &HashSet<connector::Handle>,
        pending: Option<&HdrOutput>,
        current: Option<&HdrOutput>,
    ) -> Result<Option<HdrBlob<'_>>, Error> {
        let Some(output) = pending else {
            if current.is_some() {
                self.reset_hdr(req, connectors);
            }
            return Ok(None);
        };

        let bytes = output.to_blob();
        let value = self.fd.create_property_blob(&bytes).map_err(|source| {
            Error::Access(AccessError {
                errmsg: "Failed to create the property blob of the HDR metadata",
                dev: self.fd.dev_path(),
                source,
            })
        })?;
        let blob = HdrBlob { fd: &self.fd, value };

        for conn in connectors {
            let colorspace = self.colorspace_value(req.mapping, *conn, output.colorspace())?;
            for (prop, value) in hdr_properties(req.mapping, *conn, blob.value, colorspace)? {
                req.request.add_property(*conn, prop, value);
            }
        }
        Ok(Some(blob))
    }

    fn reset_hdr(&self, req: &mut AtomicRequest<'_>, connectors: &HashSet<connector::Handle>) {
        for conn in connectors {
            let default = self
                .colorspace_value(req.mapping, *conn, ColorspaceMode::Default)
                .ok();
            for (prop, value) in default_properties(req.mapping, *conn, default) {
                req.request.add_property(*conn, prop, value);
            }
        }
    }

    /// The number that the property of the connector gives to the colorspace
    fn colorspace_value(
        &self,
        mapping: &PropMapping,
        conn: connector::Handle,
        mode: ColorspaceMode,
    ) -> Result<u64, Error> {
        let unknown = || Error::UnknownProperty {
            handle: conn.into(),
            name: COLORSPACE,
        };
        let handle = mapping.conn_prop_handle(conn, COLORSPACE)?;
        let info = self.fd.get_property(handle).map_err(|source| {
            Error::Access(AccessError {
                errmsg: "Error querying the colorspace property",
                dev: self.fd.dev_path(),
                source,
            })
        })?;
        let ValueType::Enum(values) = info.value_type() else {
            return Err(unknown());
        };
        let (_, entries) = values.values();
        find_value(entries.iter().map(|entry| (entry.value(), entry.name())), mode).ok_or_else(unknown)
    }

    /// What the display of `conn` says about HDR; `None` if it says nothing, or the connector cannot be
    /// told to send HDR
    pub fn hdr_capabilities(&self, conn: connector::Handle) -> Result<Option<HdrCapabilities>, Error> {
        if !self.active.load(Ordering::SeqCst) {
            return Err(Error::DeviceInactive);
        }
        let props = self.prop_mapping.read().unwrap();
        let (Ok(_), Ok(_), Ok(edid)) = (
            props.conn_prop_handle(conn, METADATA),
            props.conn_prop_handle(conn, COLORSPACE),
            props.conn_prop_handle(conn, "EDID"),
        ) else {
            return Ok(None);
        };

        let access = |errmsg, source| {
            Error::Access(AccessError {
                errmsg,
                dev: self.fd.dev_path(),
                source,
            })
        };
        let values = self
            .fd
            .get_properties(conn)
            .map_err(|source| access("Error querying properties", source))?;
        let Some((_, blob)) = values.into_iter().find(|(prop, _)| *prop == edid) else {
            return Ok(None);
        };
        let edid = self
            .fd
            .get_property_blob(blob)
            .map_err(|source| access("Error reading the EDID", source))?;
        Ok(HdrCapabilities::from_edid(&edid))
    }

    /// The HDR output that the next commit asks for
    pub fn hdr_output(&self) -> Option<HdrOutput> {
        self.pending.read().unwrap().hdr
    }

    /// Asks for an HDR output, or for plain SDR with `None`, from the next commit on
    ///
    /// The colorspace of a connector needs a modeset, so [`AtomicDrmSurface::commit_pending`] becomes
    /// `true`. The request is tested first: if the kernel refuses it, nothing changes.
    pub fn use_hdr(&self, output: Option<HdrOutput>) -> Result<(), Error> {
        let current = self.state.read().unwrap();
        let mut pending = self.pending.write().unwrap();
        if pending.hdr == output {
            return Ok(());
        }

        let mut wanted = pending.clone();
        wanted.hdr = output;
        let test_buffer = self.create_test_buffer(wanted.mode.size(), self.plane)?;
        let plane_config = PlaneState {
            handle: self.plane,
            config: Some(PlaneConfig {
                src: Rectangle::from_size(wanted.mode.size().into()).to_f64(),
                dst: Rectangle::from_size((wanted.mode.size().0 as i32, wanted.mode.size().1 as i32).into()),
                transform: Transform::Normal,
                alpha: 1.0,
                damage_clips: None,
                fb: test_buffer.fb,
                fence: None,
            }),
        };
        self.test_state_internal([plane_config], true, &current, &wanted)?;

        pending.hdr = output;
        Ok(())
    }
}
