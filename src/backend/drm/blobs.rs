// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Readers of the property blobs of a plane (`IN_FORMATS`, `SIZE_HINTS`)
//!
//! The blobs come from the kernel, but they are read as bytes of unknown alignment and every offset
//! and count in them is checked against the length: a short or odd blob gives fewer entries, never
//! a read out of its bounds.

use std::mem::size_of;

/// `struct drm_format_modifier_blob`: version, flags, count_formats, formats_offset, count_modifiers,
/// modifiers_offset, all `u32`
const BLOB_HEADER_SIZE: usize = 6 * size_of::<u32>();
/// `struct drm_format_modifier`: formats `u64`, offset `u32`, pad `u32`, modifier `u64`
const MODIFIER_SIZE: usize = 24;

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(size_of::<u32>())?)?;
    Some(u32::from_ne_bytes(bytes.try_into().ok()?))
}

fn read_u64(data: &[u8], at: usize) -> Option<u64> {
    let bytes = data.get(at..at.checked_add(size_of::<u64>())?)?;
    Some(u64::from_ne_bytes(bytes.try_into().ok()?))
}

/// The `(fourcc, modifier)` pairs of an `IN_FORMATS` blob
///
/// A format index past the end of the format list, or an entry that does not fit in the blob, is
/// skipped.
pub(super) fn in_formats(data: &[u8]) -> Vec<(u32, u64)> {
    let mut pairs = Vec::new();
    let (Some(count_formats), Some(formats_offset), Some(count_modifiers), Some(modifiers_offset)) = (
        read_u32(data, 8),
        read_u32(data, 12),
        read_u32(data, 16),
        read_u32(data, 20),
    ) else {
        return pairs;
    };
    if data.len() < BLOB_HEADER_SIZE {
        return pairs;
    }

    for i in 0..count_modifiers as usize {
        let Some(entry) = i
            .checked_mul(MODIFIER_SIZE)
            .and_then(|at| at.checked_add(modifiers_offset as usize))
        else {
            break;
        };
        let (Some(formats), Some(offset), Some(modifier)) = (
            read_u64(data, entry),
            read_u32(data, entry.saturating_add(8)),
            read_u64(data, entry.saturating_add(16)),
        ) else {
            break;
        };
        for bit in 0..64u32 {
            if formats & (1u64 << bit) == 0 {
                continue;
            }
            let index = u64::from(bit) + u64::from(offset);
            if index >= u64::from(count_formats) {
                continue;
            }
            let fourcc = usize::try_from(index)
                .ok()
                .and_then(|index| index.checked_mul(size_of::<u32>()))
                .and_then(|at| at.checked_add(formats_offset as usize))
                .and_then(|at| read_u32(data, at));
            if let Some(fourcc) = fourcc {
                pairs.push((fourcc, modifier));
            }
        }
    }
    pairs
}

/// The `(width, height)` pairs of a `SIZE_HINTS` blob, an array of two `u16`
pub(super) fn size_hints(data: &[u8]) -> Vec<(u16, u16)> {
    let (hints, _stray) = data.as_chunks::<4>();
    hints
        .iter()
        .map(|chunk| {
            (
                u16::from_ne_bytes([chunk[0], chunk[1]]),
                u16::from_ne_bytes([chunk[2], chunk[3]]),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{in_formats, size_hints};

    fn blob(formats: &[u32], modifiers: &[(u64, u32, u64)]) -> Vec<u8> {
        let formats_offset = 24u32;
        let modifiers_offset = formats_offset + 4 * formats.len() as u32;
        let mut data = Vec::new();
        for value in [
            1u32,
            0,
            formats.len() as u32,
            formats_offset,
            modifiers.len() as u32,
            modifiers_offset,
        ] {
            data.extend(value.to_ne_bytes());
        }
        for format in formats {
            data.extend(format.to_ne_bytes());
        }
        for (mask, offset, modifier) in modifiers {
            data.extend(mask.to_ne_bytes());
            data.extend(offset.to_ne_bytes());
            data.extend(0u32.to_ne_bytes());
            data.extend(modifier.to_ne_bytes());
        }
        data
    }

    #[test]
    fn formats_and_modifiers_are_paired_by_the_mask() {
        let data = blob(&[10, 11, 12], &[(0b101, 0, 7), (0b1, 2, 9)]);
        assert_eq!(in_formats(&data), vec![(10, 7), (12, 7), (12, 9)]);
    }

    #[test]
    fn a_format_index_past_the_list_is_skipped() {
        let data = blob(&[10], &[(0b11, 0, 7)]);
        assert_eq!(in_formats(&data), vec![(10, 7)]);
    }

    #[test]
    fn a_blob_cut_short_gives_what_fits_and_does_not_read_out_of_bounds() {
        let mut data = blob(&[10, 11], &[(0b11, 0, 7), (0b11, 0, 8)]);
        data.truncate(data.len() - 10);
        assert_eq!(in_formats(&data), vec![(10, 7), (11, 7)]);
        assert!(in_formats(&data[..10]).is_empty());
        assert!(in_formats(&[]).is_empty());
    }

    #[test]
    fn offsets_that_would_overflow_are_refused() {
        let mut data = blob(&[10], &[(0b1, 0, 7)]);
        data[20..24].copy_from_slice(&u32::MAX.to_ne_bytes());
        assert!(in_formats(&data).is_empty());
    }

    #[test]
    fn size_hints_are_read_in_pairs_and_a_stray_byte_is_ignored() {
        let mut data = Vec::new();
        for value in [64u16, 64, 128, 128] {
            data.extend(value.to_ne_bytes());
        }
        data.push(1);
        assert_eq!(size_hints(&data), vec![(64, 64), (128, 128)]);
    }
}
