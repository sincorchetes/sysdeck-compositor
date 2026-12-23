// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

fn word(blob: &[u8], at: usize) -> u16 {
    u16::from_ne_bytes([blob[at], blob[at + 1]])
}

#[test]
fn the_blob_has_the_layout_of_the_struct_of_the_kernel() {
    let blob = HdrOutput::hdr10(1000.0, 0.005).to_blob();
    assert_eq!(blob.len(), 32);
    assert_eq!(
        &blob[..4],
        [0, 0, 0, 0],
        "the type of the metadata: static type 1"
    );
    assert_eq!(blob[4], 2, "the EOTF is PQ");
    assert_eq!(blob[5], 0, "the type of the infoframe");
    assert_eq!(&blob[30..], [0, 0], "the padding of the struct");
}

#[test]
fn the_chromaticity_is_counted_in_steps_of_two_millionths() {
    let blob = HdrOutput::hdr10(1000.0, 0.005).to_blob();
    let at = |n: usize| word(&blob, 6 + 2 * n);
    assert_eq!([at(0), at(1)], [35_400, 14_600], "red");
    assert_eq!([at(2), at(3)], [8_500, 39_850], "green");
    assert_eq!([at(4), at(5)], [6_550, 2_300], "blue");
    assert_eq!([at(6), at(7)], [15_635, 16_450], "the white point");
}

#[test]
fn the_luminance_is_counted_in_candelas_and_ten_thousandths() {
    let mut output = HdrOutput::hdr10(1000.0, 0.005);
    output.max_content_light_level = 900.0;
    output.max_frame_average_light_level = 400.0;
    let blob = output.to_blob();
    assert_eq!(word(&blob, 22), 1000);
    assert_eq!(word(&blob, 24), 50);
    assert_eq!(word(&blob, 26), 900);
    assert_eq!(word(&blob, 28), 400);
}

#[test]
fn hdr10_says_that_the_content_may_reach_the_peak_of_the_display() {
    let output = HdrOutput::hdr10(600.0, 0.01);
    assert_eq!(output.max_content_light_level, 600.0);
    assert_eq!(output.max_frame_average_light_level, 600.0);
}

#[test]
fn what_does_not_fit_in_sixteen_bits_is_clamped_and_never_wrapped() {
    let mut output = HdrOutput::hdr10(1_000_000.0, 100.0);
    output.max_content_light_level = f32::INFINITY;
    output.max_frame_average_light_level = -5.0;
    output.white_point = Chromaticity { x: 9.0, y: f32::NAN };
    let blob = output.to_blob();
    assert_eq!(word(&blob, 22), u16::MAX);
    assert_eq!(word(&blob, 24), u16::MAX);
    assert_eq!(word(&blob, 26), u16::MAX);
    assert_eq!(word(&blob, 28), 0);
    assert_eq!(word(&blob, 18), u16::MAX);
    assert_eq!(word(&blob, 20), 0, "NaN is nothing");
}

#[test]
fn the_transfer_function_goes_to_the_blob_by_its_number() {
    for (eotf, code) in [
        (Eotf::TraditionalSdr, 0),
        (Eotf::TraditionalHdr, 1),
        (Eotf::Pq, 2),
        (Eotf::Hlg, 3),
    ] {
        let output = HdrOutput {
            eotf,
            ..HdrOutput::hdr10(1000.0, 0.005)
        };
        assert_eq!(output.to_blob()[4], code, "{eotf:?}");
    }
}

#[test]
fn only_sdr_keeps_the_default_colorspace() {
    let colorspace = |eotf| {
        HdrOutput {
            eotf,
            ..HdrOutput::hdr10(1000.0, 0.005)
        }
        .colorspace()
    };
    assert_eq!(colorspace(Eotf::TraditionalSdr), ColorspaceMode::Default);
    for eotf in [Eotf::TraditionalHdr, Eotf::Pq, Eotf::Hlg] {
        assert_eq!(colorspace(eotf), ColorspaceMode::Bt2020Rgb, "{eotf:?}");
    }
}

#[test]
fn the_colorspace_is_named_as_the_property_of_the_kernel_names_it() {
    assert_eq!(ColorspaceMode::Default.property_value_name(), "Default");
    assert_eq!(ColorspaceMode::Bt2020Rgb.property_value_name(), "BT2020_RGB");
}

#[test]
fn unknown_light_zeroes_the_four_luminance_words_and_nothing_else() {
    let known = HdrOutput::hdr10(1000.0, 0.005).to_blob();
    let unknown = HdrOutput::hdr10_unknown_light().to_blob();
    for at in [22, 24, 26, 28] {
        assert_eq!(word(&unknown, at), 0, "the word at byte {at}");
        assert_ne!(word(&known, at), 0, "the word at byte {at} of the known one");
    }
    // The type, the EOTF, the primaries, the white point and the padding do not change.
    assert_eq!(&unknown[..22], &known[..22]);
    assert_eq!(&unknown[30..], &known[30..]);
}

#[test]
fn unknown_light_is_hdr10_with_the_light_taken_out() {
    let unknown = HdrOutput::hdr10_unknown_light();
    let known = HdrOutput::hdr10(1000.0, 0.005);
    assert_eq!(unknown.eotf, Eotf::Pq);
    assert_eq!(unknown.primaries, known.primaries);
    assert_eq!(unknown.white_point, known.white_point);
    assert_eq!(unknown.colorspace(), ColorspaceMode::Bt2020Rgb);
    assert_eq!(
        [
            unknown.max_luminance,
            unknown.min_luminance,
            unknown.max_content_light_level,
            unknown.max_frame_average_light_level,
        ],
        [0.0; 4]
    );
}

#[test]
fn hdr10_keeps_the_peak_in_the_content_levels() {
    let output = HdrOutput::hdr10(750.0, 0.02);
    assert_eq!(output.max_luminance, 750.0);
    assert_eq!(output.min_luminance, 0.02);
    assert_eq!(output.max_content_light_level, 750.0);
    assert_eq!(output.max_frame_average_light_level, 750.0);
}
