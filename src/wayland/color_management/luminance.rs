// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The luminance range and the reference white of an image description

use wayland_protocols::wp::color_management::v1::server::wp_color_manager_v1::TransferFunction;

/// Luminance range and reference white of an image description
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Luminance {
    /// Lowest luminance, in units of 0.0001 cd/m²
    pub min: u32,
    /// Highest luminance, in cd/m²
    pub max: u32,
    /// Luminance of the reference white, in cd/m²
    pub reference: u32,
}

impl Luminance {
    /// The luminance the protocol assumes for sRGB content
    pub const SRGB: Luminance = Luminance {
        min: 2000,
        max: 80,
        reference: 80,
    };

    /// What the protocol implies for BT.1886, from Rec. ITU-R BT.2035
    pub const BT1886: Luminance = Luminance {
        min: 100,
        max: 100,
        reference: 100,
    };

    /// What the protocol implies for the perceptual quantizer (ST 2084)
    pub const PQ: Luminance = Luminance {
        min: 50,
        max: 10_000,
        reference: 203,
    };

    /// What the protocol implies for hybrid log-gamma, on a display that peaks at 1000 cd/m²
    pub const HLG: Luminance = Luminance {
        min: 50,
        max: 1000,
        reference: 203,
    };

    /// The luminance that a transfer function implies when nothing else says
    ///
    /// The protocol names the defaults of BT.1886, PQ and HLG; any other function is taken as sRGB.
    pub fn for_transfer(transfer: TransferFunction) -> Self {
        match transfer {
            TransferFunction::Bt1886 => Self::BT1886,
            TransferFunction::St2084Pq => Self::PQ,
            TransferFunction::Hlg => Self::HLG,
            _ => Self::SRGB,
        }
    }
}

#[cfg(test)]
mod tests;
