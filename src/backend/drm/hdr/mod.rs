// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! HDR output of a connector: what the display can do, and what to tell it
//!
//! A display lists the electro-optical transfer functions (EOTF) and the luminance it supports in the
//! HDR static metadata block of its EDID ([`HdrCapabilities`]). A compositor that sends HDR to it sets
//! the `Colorspace` and `HDR_OUTPUT_METADATA` properties of the connector ([`HdrOutput`]).

mod capabilities;
mod metadata;

pub use capabilities::HdrCapabilities;
pub use metadata::{Chromaticity, ColorspaceMode, HdrOutput};

/// An electro-optical transfer function that a display can be told to use
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Eotf {
    /// The gamma of a traditional SDR display
    TraditionalSdr,
    /// The gamma of a traditional HDR display
    TraditionalHdr,
    /// SMPTE ST 2084, the perceptual quantizer (HDR10)
    Pq,
    /// Hybrid log-gamma (ARIB STD-B67)
    Hlg,
}

impl Eotf {
    /// The number of the EOTF in the CTA-861 data block and in the metadata of the kernel
    pub(super) const fn code(self) -> u8 {
        match self {
            Eotf::TraditionalSdr => 0,
            Eotf::TraditionalHdr => 1,
            Eotf::Pq => 2,
            Eotf::Hlg => 3,
        }
    }
}
