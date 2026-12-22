// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The properties of a connector that make it send HDR, and those that put it back to SDR

use std::ffi::CStr;

use super::*;
use crate::backend::drm::hdr::ColorspaceMode;

pub(super) const COLORSPACE: &str = "Colorspace";
pub(super) const METADATA: &str = "HDR_OUTPUT_METADATA";

/// The properties of `conn` that make it send HDR: the metadata and the colorspace
pub(super) fn hdr_properties(
    mapping: &PropMapping,
    conn: connector::Handle,
    metadata: property::Value<'static>,
    colorspace: u64,
) -> Result<[(property::Handle, property::Value<'static>); 2], Error> {
    Ok([
        (mapping.conn_prop_handle(conn, METADATA)?, metadata),
        (
            mapping.conn_prop_handle(conn, COLORSPACE)?,
            property::Value::UnsignedRange(colorspace),
        ),
    ])
}

/// The properties of `conn` that put it back to plain SDR
///
/// A property that the connector does not have is left out, and so is the colorspace if `colorspace`,
/// the number of the default one, is not known.
pub(super) fn default_properties(
    mapping: &PropMapping,
    conn: connector::Handle,
    colorspace: Option<u64>,
) -> Vec<(property::Handle, property::Value<'static>)> {
    let metadata = mapping
        .conn_prop_handle(conn, METADATA)
        .map(|prop| (prop, property::Value::Blob(0)));
    let colorspace = colorspace.and_then(|value| {
        mapping
            .conn_prop_handle(conn, COLORSPACE)
            .ok()
            .map(|prop| (prop, property::Value::UnsignedRange(value)))
    });
    metadata.into_iter().chain(colorspace).collect()
}

/// The number of the entry of the enum of the property that is called as `mode` is
pub(super) fn find_value<'a>(
    mut entries: impl Iterator<Item = (u64, &'a CStr)>,
    mode: ColorspaceMode,
) -> Option<u64> {
    let wanted = mode.property_value_name().as_bytes();
    entries
        .find(|(_, name)| name.to_bytes() == wanted)
        .map(|(value, _)| value)
}

#[cfg(test)]
mod tests;
