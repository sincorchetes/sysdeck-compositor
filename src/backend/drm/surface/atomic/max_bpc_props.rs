// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The property of a connector that limits the bits per component of what it sends, and what is written to it
//!
//! What to write is decided here from facts about the connectors, with nothing asked of the kernel, so
//! that it can be tested without a device.

use std::collections::HashMap;

use super::*;

pub(super) const MAX_BPC: &str = "max bpc";

/// The property `max bpc` of a connector and the range of values that it accepts, if it has it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ConnectorBpc {
    pub(super) conn: connector::Handle,
    pub(super) prop: Option<(property::Handle, (u64, u64))>,
}

/// What is wrong with a request for a number of bits
#[derive(Debug, PartialEq, Eq)]
pub(super) enum BpcError {
    /// No connector of the surface has the property
    NoConnectorHasIt,
    /// A connector has the property and does not accept the value
    OutOfRange {
        conn: connector::Handle,
        bpc: u8,
        range: (u64, u64),
    },
}

/// The values of a request for connectors: the connector, the property and the value to write
pub(super) type Writes = Vec<(connector::Handle, property::Handle, u64)>;

/// The range `(min, max)` of the values of a property that is a range
pub(super) fn range_of(value_type: &property::ValueType) -> Option<(u64, u64)> {
    match value_type {
        property::ValueType::UnsignedRange(min, max) => Some((*min, *max)),
        property::ValueType::SignedRange(min, max) => {
            Some((u64::try_from(*min).unwrap_or(0), u64::try_from(*max).unwrap_or(0)))
        }
        _ => None,
    }
}

/// What to write to force `bpc` bits on the connectors that have the property
///
/// A connector of a cloned output that does not have the property is left as it is. If none has it, or one
/// of those that have it does not accept `bpc`, nothing is written.
pub(super) fn forced(connectors: &[ConnectorBpc], bpc: u8) -> Result<Writes, BpcError> {
    let mut writes = Writes::new();
    for facts in connectors {
        let Some((prop, range @ (min, max))) = facts.prop else {
            continue;
        };
        if !(min..=max).contains(&u64::from(bpc)) {
            return Err(BpcError::OutOfRange {
                conn: facts.conn,
                bpc,
                range,
            });
        }
        writes.push((facts.conn, prop, u64::from(bpc)));
    }
    if writes.is_empty() {
        return Err(BpcError::NoConnectorHasIt);
    }
    Ok(writes)
}

/// What to write to give back to the connectors the value they had before they were forced
///
/// The value of each is brought into the range that its property accepts now, which may not be the one it
/// had then: the display of a connector can have been changed.
pub(super) fn restored(connectors: &[ConnectorBpc], originals: &HashMap<connector::Handle, u64>) -> Writes {
    connectors
        .iter()
        .filter_map(|facts| {
            let (prop, (min, max)) = facts.prop?;
            let original = *originals.get(&facts.conn)?;
            // a range upside down gives its lower end
            let top = Ord::max(max, min);
            Some((facts.conn, prop, Ord::min(Ord::max(original, min), top)))
        })
        .collect()
}

/// What the connectors of the surface need for the bits that the next commit asks for
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Force this number of bits
    Force(u8),
    /// Give the original values back: the bits were forced and are not any more
    Restore,
    /// Nothing was forced and nothing is
    Keep,
}

pub(super) fn step(pending: Option<u8>, current: Option<u8>) -> Step {
    match (pending, current) {
        (Some(bpc), _) => Step::Force(bpc),
        (None, Some(_)) => Step::Restore,
        (None, None) => Step::Keep,
    }
}

/// Whether the connectors that leave the surface get their original value back: only if the bits were forced
pub(super) fn gives_back_removed(current: Option<u8>, removed: &[connector::Handle]) -> bool {
    current.is_some() && !removed.is_empty()
}

/// The value of `prop` among the `(property, value)` pairs of a connector
pub(super) fn value_of(
    values: impl IntoIterator<Item = (property::Handle, u64)>,
    prop: property::Handle,
) -> Option<u64> {
    values
        .into_iter()
        .find(|(id, _)| *id == prop)
        .map(|(_, value)| value)
}

/// Drops the value kept of the connectors that are not in `keep`
pub(super) fn forget_except(
    originals: &mut HashMap<connector::Handle, u64>,
    keep: &HashSet<connector::Handle>,
) {
    originals.retain(|conn, _| keep.contains(conn));
}

#[cfg(test)]
mod tests;
