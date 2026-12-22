// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

/// The extended tag of the HDR static metadata block and what follows it
fn hdr_block(payload: &[u8]) -> Vec<u8> {
    let mut block = vec![
        (CTA_EXTENDED_TAG << 5) | (payload.len() as u8 + 1),
        HDR_STATIC_METADATA_TAG,
    ];
    block.extend_from_slice(payload);
    block
}

fn cta_extension(data_blocks: &[u8]) -> Vec<u8> {
    let mut block = vec![0u8; EDID_BLOCK];
    block[0] = CTA_EXTENSION_TAG;
    block[1] = 3;
    block[2] = (CTA_DATA_BLOCKS_START + data_blocks.len()) as u8;
    block[CTA_DATA_BLOCKS_START..CTA_DATA_BLOCKS_START + data_blocks.len()].copy_from_slice(data_blocks);
    block
}

fn edid_with(extensions: &[Vec<u8>]) -> Vec<u8> {
    let mut edid = vec![0u8; EDID_BLOCK];
    edid[EXTENSION_COUNT] = extensions.len() as u8;
    for extension in extensions {
        edid.extend_from_slice(extension);
    }
    edid
}

fn hdr10_display() -> Vec<u8> {
    // SDR, PQ and HLG; static metadata type 1; 50·2^(128/32) = 800; the same for the average; min code 20
    edid_with(&[cta_extension(&hdr_block(&[
        0b0000_1101,
        0b0000_0001,
        128,
        128,
        20,
    ]))])
}

#[test]
fn a_display_lists_the_transfer_functions_it_accepts() {
    let hdr = HdrCapabilities::from_edid(&hdr10_display()).unwrap();
    assert!(hdr.supports(Eotf::TraditionalSdr));
    assert!(!hdr.supports(Eotf::TraditionalHdr));
    assert!(hdr.supports(Eotf::Pq));
    assert!(hdr.supports(Eotf::Hlg));
}

#[test]
fn the_luminance_is_decoded_as_the_standard_says() {
    let hdr = HdrCapabilities::from_edid(&hdr10_display()).unwrap();
    assert_eq!(hdr.max_luminance, Some(800.0));
    assert_eq!(hdr.max_frame_average_luminance, Some(800.0));
    let min = hdr.min_luminance.unwrap();
    assert!(
        (min - 800.0 * (20.0f32 / 255.0).powi(2) / 100.0).abs() < 1e-6,
        "{min}"
    );
}

#[test]
fn a_code_of_zero_means_that_the_display_does_not_say() {
    let edid = edid_with(&[cta_extension(&hdr_block(&[0b0000_0100, 1, 0, 0, 0]))]);
    let hdr = HdrCapabilities::from_edid(&edid).unwrap();
    assert!(hdr.supports(Eotf::Pq));
    assert_eq!(hdr.max_luminance, None);
    assert_eq!(hdr.max_frame_average_luminance, None);
    assert_eq!(hdr.min_luminance, None);
}

#[test]
fn the_luminance_values_are_optional() {
    let edid = edid_with(&[cta_extension(&hdr_block(&[0b0000_0100, 1]))]);
    let hdr = HdrCapabilities::from_edid(&edid).unwrap();
    assert!(hdr.supports(Eotf::Pq));
    assert_eq!(hdr.max_luminance, None);
    assert_eq!(hdr.min_luminance, None);
}

#[test]
fn the_minimum_needs_the_maximum_to_mean_anything() {
    let edid = edid_with(&[cta_extension(&hdr_block(&[0b0000_0100, 1, 0, 0, 20]))]);
    assert_eq!(HdrCapabilities::from_edid(&edid).unwrap().min_luminance, None);
}

#[test]
fn bits_that_are_not_a_transfer_function_are_ignored() {
    let edid = edid_with(&[cta_extension(&hdr_block(&[0b1111_0000, 1]))]);
    let hdr = HdrCapabilities::from_edid(&edid).unwrap();
    for eotf in [Eotf::TraditionalSdr, Eotf::TraditionalHdr, Eotf::Pq, Eotf::Hlg] {
        assert!(!hdr.supports(eotf));
    }
}

#[test]
fn the_block_is_found_after_other_blocks_and_in_a_later_extension() {
    let video = [(2u8 << 5) | 3, 1, 2, 3];
    let mut blocks = video.to_vec();
    blocks.extend(hdr_block(&[0b0000_0100, 1, 64, 64, 10]));
    let other_extension = {
        let mut block = vec![0u8; EDID_BLOCK];
        block[0] = 0x70; // the DisplayID extension
        block
    };
    let edid = edid_with(&[other_extension, cta_extension(&blocks)]);
    let hdr = HdrCapabilities::from_edid(&edid).unwrap();
    assert!(hdr.supports(Eotf::Pq));
    assert_eq!(hdr.max_luminance, Some(200.0));
}

#[test]
fn a_display_without_the_block_has_no_hdr() {
    let edid = edid_with(&[cta_extension(&[(2u8 << 5) | 3, 1, 2, 3])]);
    assert_eq!(HdrCapabilities::from_edid(&edid), None);
    assert_eq!(HdrCapabilities::from_edid(&edid_with(&[])), None);
}

#[test]
fn an_extended_block_of_another_kind_is_not_hdr() {
    let colorimetry = [(CTA_EXTENDED_TAG << 5) | 3, 5, 0xff, 0];
    let edid = edid_with(&[cta_extension(&colorimetry)]);
    assert_eq!(HdrCapabilities::from_edid(&edid), None);
}

#[test]
fn an_edid_that_is_cut_short_is_not_read_past_its_end() {
    let edid = hdr10_display();
    for length in 0..edid.len() {
        // none of these may panic
        let _ = HdrCapabilities::from_edid(&edid[..length]);
    }
    assert_eq!(HdrCapabilities::from_edid(&edid[..EDID_BLOCK + 10]), None);
}

#[test]
fn a_block_that_says_it_is_longer_than_what_is_left_is_ignored() {
    let mut blocks = hdr_block(&[0b0000_0100, 1, 64]);
    blocks[0] = (CTA_EXTENDED_TAG << 5) | 0x1f;
    let edid = edid_with(&[cta_extension(&blocks)]);
    assert_eq!(HdrCapabilities::from_edid(&edid), None);
}

#[test]
fn a_block_with_no_room_for_the_descriptors_is_ignored() {
    let edid = edid_with(&[cta_extension(&hdr_block(&[0b0000_0100]))]);
    assert_eq!(HdrCapabilities::from_edid(&edid), None);
}

#[test]
fn an_offset_of_the_data_blocks_that_makes_no_sense_is_not_followed() {
    let mut extension = cta_extension(&hdr_block(&[0b0000_0100, 1]));
    extension[2] = 0; // below where the blocks start
    assert_eq!(HdrCapabilities::from_edid(&edid_with(&[extension.clone()])), None);
    extension[2] = 255; // past the end of the block
    let _ = HdrCapabilities::from_edid(&edid_with(&[extension]));
}

#[test]
fn any_bytes_are_read_without_a_panic() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..2000 {
        let mut edid = vec![0u8; EDID_BLOCK * 3];
        for byte in &mut edid {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *byte = (seed >> 24) as u8;
        }
        edid[EXTENSION_COUNT] = 2;
        edid[EDID_BLOCK] = CTA_EXTENSION_TAG;
        edid[EDID_BLOCK * 2] = CTA_EXTENSION_TAG;
        let _ = HdrCapabilities::from_edid(&edid);
    }
}
