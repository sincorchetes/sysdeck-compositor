// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a display says it can do in HDR, read from its EDID

use super::Eotf;

const EDID_BLOCK: usize = 128;
const EXTENSION_COUNT: usize = 126;
const CTA_EXTENSION_TAG: u8 = 0x02;
const CTA_DATA_BLOCKS_START: usize = 4;
const CTA_EXTENDED_TAG: u8 = 7;
const HDR_STATIC_METADATA_TAG: u8 = 6;

/// The HDR static metadata block of the EDID of a display
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HdrCapabilities {
    eotfs: u8,
    /// The most luminance that the display can show, in cd/m², if it says so
    pub max_luminance: Option<f32>,
    /// The most luminance that it can keep over the whole picture, in cd/m², if it says so
    pub max_frame_average_luminance: Option<f32>,
    /// The least luminance that it can show, in cd/m², if it says so
    pub min_luminance: Option<f32>,
}

impl HdrCapabilities {
    /// Whether the display accepts the transfer function
    pub fn supports(&self, eotf: Eotf) -> bool {
        self.eotfs & (1 << eotf.code()) != 0
    }

    /// Reads the HDR capabilities of an EDID
    ///
    /// The result is `None` when the EDID has no HDR static metadata block, or when it is cut short.
    /// Nothing in `edid` can make this panic.
    pub fn from_edid(edid: &[u8]) -> Option<Self> {
        let extensions = usize::from(*edid.get(EXTENSION_COUNT)?);
        (1..=extensions)
            .filter_map(|n| edid.get(n * EDID_BLOCK..(n + 1) * EDID_BLOCK))
            .filter(|block| block[0] == CTA_EXTENSION_TAG)
            .find_map(Self::from_cta_block)
    }

    fn from_cta_block(block: &[u8]) -> Option<Self> {
        let end = usize::from(block[2]).clamp(CTA_DATA_BLOCKS_START, EDID_BLOCK);
        let mut rest = &block[CTA_DATA_BLOCKS_START..end];
        while let Some((&header, tail)) = rest.split_first() {
            let length = usize::from(header & 0x1f);
            let data = tail.get(..length)?;
            if header >> 5 == CTA_EXTENDED_TAG && data.first() == Some(&HDR_STATIC_METADATA_TAG) {
                return Self::from_static_metadata(&data[1..]);
            }
            rest = &tail[length..];
        }
        None
    }

    /// `data` follows the extended tag: the EOTFs, the descriptors, then up to three luminance values
    fn from_static_metadata(data: &[u8]) -> Option<Self> {
        let eotfs = *data.first()?;
        data.get(1)?;
        let max = data.get(2).copied().and_then(max_luminance);
        let min = match (max, data.get(4)) {
            (Some(max), Some(&code)) => min_luminance(max, code),
            _ => None,
        };
        Some(Self {
            eotfs: eotfs & 0x0f,
            max_luminance: max,
            max_frame_average_luminance: data.get(3).copied().and_then(max_luminance),
            min_luminance: min,
        })
    }
}

/// 50 · 2^(code / 32) cd/m²; the code 0 means that the display does not say
fn max_luminance(code: u8) -> Option<f32> {
    (code != 0).then(|| 50.0 * (f32::from(code) / 32.0).exp2())
}

/// max · (code / 255)² / 100 cd/m²; the code 0 means that the display does not say
fn min_luminance(max: f32, code: u8) -> Option<f32> {
    (code != 0).then(|| max * (f32::from(code) / 255.0).powi(2) / 100.0)
}

#[cfg(test)]
mod tests;
