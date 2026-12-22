// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Transfer functions: how a color is encoded in a value from 0 to 1

/// The luminance that the value 1 of the perceptual quantizer stands for, in cd/m²
pub const PQ_PEAK_NITS: f32 = 10_000.0;

const PQ_M1: f64 = 2610.0 / 16384.0;
const PQ_M2: f64 = 2523.0 / 4096.0 * 128.0;
const PQ_C1: f64 = 3424.0 / 4096.0;
const PQ_C2: f64 = 2413.0 / 4096.0 * 32.0;
const PQ_C3: f64 = 2392.0 / 4096.0 * 32.0;

/// How the values of a color are encoded
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Transfer {
    /// No encoding: the value is the light
    Linear,
    /// The piecewise function of sRGB (IEC 61966-2-1)
    Srgb,
    /// A power of 2.2
    Gamma22,
    /// SMPTE ST 2084, the perceptual quantizer: 1 is [`PQ_PEAK_NITS`]
    Pq,
}

impl Transfer {
    /// The light that an encoded value stands for
    ///
    /// For [`Transfer::Pq`] the result is in units of [`PQ_PEAK_NITS`]; for the others, in units of the
    /// white of the content. Anything below 0 is taken as 0, and NaN is 0.
    pub fn to_linear(self, encoded: f32) -> f32 {
        let e = f64::from(encoded.max(0.0));
        let linear = match self {
            Transfer::Linear => e,
            Transfer::Srgb if e <= 0.04045 => e / 12.92,
            Transfer::Srgb => ((e + 0.055) / 1.055).powf(2.4),
            Transfer::Gamma22 => e.powf(2.2),
            Transfer::Pq => {
                let p = e.min(1.0).powf(1.0 / PQ_M2);
                ((p - PQ_C1).max(0.0) / (PQ_C2 - PQ_C3 * p)).powf(1.0 / PQ_M1)
            }
        };
        linear as f32
    }

    /// The encoded value of some light, from 0 to 1
    ///
    /// The inverse of [`Transfer::to_linear`]: anything below 0 is taken as 0, and NaN is 0. Light above
    /// [`PQ_PEAK_NITS`] is cut to it for [`Transfer::Pq`]; the other functions go past 1 as the light does.
    pub fn from_linear(self, linear: f32) -> f32 {
        let l = f64::from(linear.max(0.0));
        let encoded = match self {
            Transfer::Linear => l,
            Transfer::Srgb if l <= 0.003_130_8 => l * 12.92,
            Transfer::Srgb => 1.055 * l.powf(1.0 / 2.4) - 0.055,
            Transfer::Gamma22 => l.powf(1.0 / 2.2),
            // the formula gives 7e-7 for no light at all; black has to be black
            Transfer::Pq if l == 0.0 => 0.0,
            Transfer::Pq => {
                let p = l.min(1.0).powf(PQ_M1);
                ((PQ_C1 + PQ_C2 * p) / (1.0 + PQ_C3 * p)).powf(PQ_M2)
            }
        };
        encoded as f32
    }
}

#[cfg(test)]
mod tests;
