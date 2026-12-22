// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The math of color: what a renderer does to turn the colors of a client into those of an output
//!
//! This is the reference for the shaders: they must give what [`Conversion::apply`] gives.
//!
//! The light of SDR content is counted in units of its white, which a display shows as
//! [`Conversion::sdr_white_nits`]; the light of PQ content is counted in [`PQ_PEAK_NITS`].

mod primaries;
mod transfer;

pub use primaries::Primaries;
pub use transfer::{PQ_PEAK_NITS, Transfer};

/// How the colors of a surface or of an output are made
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorSpace {
    /// The colors of the red, green and blue
    pub primaries: Primaries,
    /// How a value is encoded
    pub transfer: Transfer,
}

impl ColorSpace {
    /// What clients draw in unless they say otherwise
    pub const SRGB: ColorSpace = ColorSpace {
        primaries: Primaries::SRGB,
        transfer: Transfer::Srgb,
    };
    /// HDR10
    pub const HDR10: ColorSpace = ColorSpace {
        primaries: Primaries::BT2020,
        transfer: Transfer::Pq,
    };
}

/// What it takes to turn a color of one color space into one of another
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conversion {
    from: ColorSpace,
    to: ColorSpace,
    matrix: [[f32; 3]; 3],
    sdr_white_nits: f32,
}

impl Conversion {
    /// `sdr_white_nits` is the luminance that the white of SDR content is shown with on an HDR output
    ///
    /// `None` if the white points of the primaries differ, or if `sdr_white_nits` is not a luminance
    /// that [`PQ_PEAK_NITS`] can hold.
    pub fn new(from: ColorSpace, to: ColorSpace, sdr_white_nits: f32) -> Option<Self> {
        if !(sdr_white_nits > 0.0 && sdr_white_nits <= PQ_PEAK_NITS) {
            return None;
        }
        Some(Self {
            from,
            to,
            matrix: from.primaries.matrix_to(&to.primaries)?,
            sdr_white_nits,
        })
    }

    /// The color space that the colors come in
    pub fn source(&self) -> &ColorSpace {
        &self.from
    }

    /// The color space that the colors go to
    pub fn destination(&self) -> &ColorSpace {
        &self.to
    }

    /// The luminance that the white of SDR content is shown with
    pub fn sdr_white_nits(&self) -> f32 {
        self.sdr_white_nits
    }

    /// The matrix between the primaries, for the rows of linear light `[r, g, b]`: `matrix · rgb`
    pub fn matrix(&self) -> [[f32; 3]; 3] {
        self.matrix
    }

    /// How many units of the light of `space` a cd/m² is
    pub fn nits_per_unit(&self, space: &ColorSpace) -> f32 {
        match space.transfer {
            Transfer::Pq => PQ_PEAK_NITS,
            _ => self.sdr_white_nits,
        }
    }

    /// The color `rgb`, encoded as `from` says, encoded as `to` says
    ///
    /// What `to` cannot show (negative light, which is what a color out of its primaries comes to) is
    /// cut to 0.
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let to_nits = self.nits_per_unit(&self.from);
        let from_nits = self.nits_per_unit(&self.to);
        let light = rgb.map(|v| self.from.transfer.to_linear(v) * to_nits);
        let mixed = self
            .matrix
            .map(|row| row.iter().zip(light).map(|(m, l)| m * l).sum::<f32>());
        mixed.map(|nits| self.to.transfer.from_linear(nits.max(0.0) / from_nits))
    }
}

#[cfg(test)]
mod tests;
