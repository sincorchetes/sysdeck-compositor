// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What to tell a display that gets HDR: the `Colorspace` and `HDR_OUTPUT_METADATA` of its connector

use super::Eotf;

/// The size of `struct hdr_output_metadata` of the kernel
pub const METADATA_BLOB_SIZE: usize = 32;

/// A point of the CIE 1931 chromaticity diagram
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chromaticity {
    /// The x coordinate, from 0 to 1
    pub x: f32,
    /// The y coordinate, from 0 to 1
    pub y: f32,
}

impl Chromaticity {
    const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// The kernel counts in steps of 0.00002
    fn to_kernel(self) -> [u16; 2] {
        [units(self.x, 50_000.0), units(self.y, 50_000.0)]
    }
}

/// The `Colorspace` property of a connector: how the display reads the colors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorspaceMode {
    /// What the driver picks (sRGB)
    Default,
    /// ITU-R BT.2020 with RGB, which HDR10 needs
    Bt2020Rgb,
}

impl ColorspaceMode {
    /// The name of the value in the enum of the property
    pub fn property_value_name(self) -> &'static str {
        match self {
            ColorspaceMode::Default => "Default",
            ColorspaceMode::Bt2020Rgb => "BT2020_RGB",
        }
    }
}

/// The static HDR metadata (CTA-861-G) that a compositor sends to a display
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HdrOutput {
    /// The transfer function of what is sent
    pub eotf: Eotf,
    /// The red, green and blue primaries of the mastering display
    pub primaries: [Chromaticity; 3],
    /// The white point of the mastering display
    pub white_point: Chromaticity,
    /// The most luminance of the mastering display, in cd/m²
    pub max_luminance: f32,
    /// The least luminance of the mastering display, in cd/m²
    pub min_luminance: f32,
    /// The brightest pixel of the content, in cd/m²
    pub max_content_light_level: f32,
    /// The brightest frame average of the content, in cd/m²
    pub max_frame_average_light_level: f32,
}

impl HdrOutput {
    /// HDR10: PQ with the BT.2020 primaries and the D65 white point
    pub fn hdr10(max_luminance: f32, min_luminance: f32) -> Self {
        Self::hdr10_with_light(max_luminance, min_luminance, max_luminance, max_luminance)
    }

    /// HDR10 for a display that does not say how much light it gives
    ///
    /// The four luminance fields (the most and the least of the mastering display, the brightest pixel
    /// and the brightest frame average of the content) are all `0`: nothing is made up. The EOTF, the
    /// primaries and the white point are those of [`HdrOutput::hdr10`]. What a display does with a
    /// `0` is up to its firmware; this crate does not claim that the standard gives `0` a meaning.
    pub fn hdr10_unknown_light() -> Self {
        Self::hdr10_with_light(0.0, 0.0, 0.0, 0.0)
    }

    fn hdr10_with_light(
        max_luminance: f32,
        min_luminance: f32,
        max_content_light_level: f32,
        max_frame_average_light_level: f32,
    ) -> Self {
        Self {
            eotf: Eotf::Pq,
            primaries: [
                Chromaticity::new(0.708, 0.292),
                Chromaticity::new(0.170, 0.797),
                Chromaticity::new(0.131, 0.046),
            ],
            white_point: Chromaticity::new(0.3127, 0.3290),
            max_luminance,
            min_luminance,
            max_content_light_level,
            max_frame_average_light_level,
        }
    }

    /// The colorspace that the connector needs for this output
    pub fn colorspace(&self) -> ColorspaceMode {
        match self.eotf {
            Eotf::TraditionalSdr => ColorspaceMode::Default,
            Eotf::TraditionalHdr | Eotf::Pq | Eotf::Hlg => ColorspaceMode::Bt2020Rgb,
        }
    }

    /// The bytes of a `struct hdr_output_metadata`, the blob of `HDR_OUTPUT_METADATA`
    ///
    /// Values that do not fit are clamped, never wrapped.
    pub fn to_blob(&self) -> [u8; METADATA_BLOB_SIZE] {
        let [red, green, blue] = self.primaries;
        let [r, g, b, white] = [red, green, blue, self.white_point].map(Chromaticity::to_kernel);
        let words = [
            r[0],
            r[1],
            g[0],
            g[1],
            b[0],
            b[1],
            white[0],
            white[1],
            units(self.max_luminance, 1.0),
            units(self.min_luminance, 10_000.0),
            units(self.max_content_light_level, 1.0),
            units(self.max_frame_average_light_level, 1.0),
        ];

        let mut blob = [0u8; METADATA_BLOB_SIZE];
        // metadata_type 0: static metadata type 1, which is the only one that exists
        blob[4] = self.eotf.code();
        for (n, word) in words.into_iter().enumerate() {
            blob[6 + 2 * n..8 + 2 * n].copy_from_slice(&word.to_ne_bytes());
        }
        blob
    }
}

/// `value` in steps of `1 / per_unit`, clamped to what 16 bits hold; NaN is 0
fn units(value: f32, per_unit: f32) -> u16 {
    (value * per_unit).round().clamp(0.0, f32::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests;
