// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

fn close(a: [f32; 3], b: [f32; 3], tolerance: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tolerance)
}

fn to_hdr10(sdr_white_nits: f32) -> Conversion {
    Conversion::new(ColorSpace::SRGB, ColorSpace::HDR10, sdr_white_nits).unwrap()
}

#[test]
fn the_white_of_sdr_is_shown_with_the_luminance_that_was_chosen() {
    let white = to_hdr10(203.0).apply([1.0, 1.0, 1.0]);
    let expected = Transfer::Pq.from_linear(203.0 / PQ_PEAK_NITS);
    assert!(close(white, [expected; 3], 1e-4), "{white:?} {expected}");
    assert!(close(white, [0.581; 3], 3e-3), "{white:?}");

    let brighter = to_hdr10(400.0).apply([1.0, 1.0, 1.0]);
    assert!(brighter[0] > white[0]);
}

#[test]
fn black_stays_black_both_ways() {
    assert_eq!(to_hdr10(203.0).apply([0.0; 3]), [0.0; 3]);
    let back = Conversion::new(ColorSpace::HDR10, ColorSpace::SRGB, 203.0).unwrap();
    assert_eq!(back.apply([0.0; 3]), [0.0; 3]);
}

#[test]
fn the_same_space_changes_nothing() {
    let same = Conversion::new(ColorSpace::SRGB, ColorSpace::SRGB, 203.0).unwrap();
    for rgb in [[0.0; 3], [1.0; 3], [0.2, 0.5, 0.9], [0.9, 0.1, 0.4]] {
        assert!(close(same.apply(rgb), rgb, 1e-5), "{rgb:?}");
    }
    let hdr = Conversion::new(ColorSpace::HDR10, ColorSpace::HDR10, 203.0).unwrap();
    assert!(close(hdr.apply([0.3, 0.6, 0.9]), [0.3, 0.6, 0.9], 2e-4));
}

#[test]
fn the_white_of_an_hdr_picture_at_the_chosen_luminance_is_the_white_of_sdr() {
    let back = Conversion::new(ColorSpace::HDR10, ColorSpace::SRGB, 203.0).unwrap();
    let white_code = Transfer::Pq.from_linear(203.0 / PQ_PEAK_NITS);
    assert!(close(back.apply([white_code; 3]), [1.0; 3], 1e-3));
}

#[test]
fn light_brighter_than_the_white_of_sdr_goes_past_one_for_the_renderer_to_cut() {
    let back = Conversion::new(ColorSpace::HDR10, ColorSpace::SRGB, 203.0).unwrap();
    let code = Transfer::Pq.from_linear(1000.0 / PQ_PEAK_NITS);
    assert!(back.apply([code; 3])[0] > 1.0);
}

#[test]
fn a_color_that_the_output_cannot_show_is_cut_to_black_in_that_channel() {
    let back = Conversion::new(ColorSpace::HDR10, ColorSpace::SRGB, 203.0).unwrap();
    let code = Transfer::Pq.from_linear(100.0 / PQ_PEAK_NITS);
    // the green of BT.2020 is outside what sRGB can show: red and blue would be negative
    let green = back.apply([0.0, code, 0.0]);
    assert_eq!(green[0], 0.0);
    assert_eq!(green[2], 0.0);
    assert!(green[1] > 0.0);
}

#[test]
fn srgb_content_stays_inside_the_primaries_of_hdr10() {
    let hdr = to_hdr10(203.0);
    for rgb in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.3, 0.7, 0.2]] {
        let out = hdr.apply(rgb);
        assert!(out.iter().all(|v| (0.0..=1.0).contains(v)), "{rgb:?} -> {out:?}");
    }
}

#[test]
fn going_to_hdr10_and_back_gives_the_color_back() {
    let there = to_hdr10(203.0);
    let back = Conversion::new(ColorSpace::HDR10, ColorSpace::SRGB, 203.0).unwrap();
    for rgb in [
        [0.1, 0.2, 0.3],
        [0.9, 0.5, 0.1],
        [1.0, 1.0, 1.0],
        [0.02, 0.02, 0.02],
    ] {
        let round = back.apply(there.apply(rgb));
        assert!(close(round, rgb, 5e-3), "{rgb:?} -> {round:?}");
    }
}

#[test]
fn a_conversion_says_what_it_is_made_of() {
    let conversion = to_hdr10(300.0);
    assert_eq!(conversion.sdr_white_nits(), 300.0);
    assert_eq!(
        conversion.matrix(),
        Primaries::SRGB.matrix_to(&Primaries::BT2020).unwrap()
    );
    assert_eq!(conversion.nits_per_unit(&ColorSpace::SRGB), 300.0);
    assert_eq!(conversion.nits_per_unit(&ColorSpace::HDR10), PQ_PEAK_NITS);
}

#[test]
fn a_conversion_needs_a_white_that_a_display_can_show() {
    for nits in [0.0, -1.0, f32::NAN, f32::INFINITY, PQ_PEAK_NITS + 1.0] {
        assert_eq!(
            Conversion::new(ColorSpace::SRGB, ColorSpace::HDR10, nits),
            None,
            "{nits}"
        );
    }
    assert!(Conversion::new(ColorSpace::SRGB, ColorSpace::HDR10, PQ_PEAK_NITS).is_some());
    assert!(Conversion::new(ColorSpace::SRGB, ColorSpace::HDR10, 0.1).is_some());
}

#[test]
fn spaces_with_other_white_points_cannot_be_converted() {
    let warm = ColorSpace {
        primaries: Primaries {
            white: [0.3457, 0.3585],
            ..Primaries::SRGB
        },
        transfer: Transfer::Srgb,
    };
    assert_eq!(Conversion::new(warm, ColorSpace::HDR10, 203.0), None);
}
