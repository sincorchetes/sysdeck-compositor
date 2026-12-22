// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use crate::backend::renderer::colorspace::PQ_PEAK_NITS;

fn described(primaries: Primaries, transfer: TransferFunction) -> ImageDescription {
    ImageDescription::named(primaries, transfer)
}

#[test]
fn what_the_renderer_knows_has_a_color_space() {
    assert_eq!(ImageDescription::srgb().color_space(), Some(ColorSpace::SRGB));
    assert_eq!(ImageDescription::hdr10().color_space(), Some(ColorSpace::HDR10));
    let p3 = described(Primaries::DisplayP3, TransferFunction::Gamma22);
    assert_eq!(
        p3.color_space(),
        Some(ColorSpace {
            primaries: RendererPrimaries::DISPLAY_P3,
            transfer: Transfer::Gamma22
        })
    );
    let linear = described(Primaries::Srgb, TransferFunction::ExtLinear);
    assert_eq!(linear.color_space().unwrap().transfer, Transfer::Linear);
}

#[test]
fn both_names_of_the_srgb_curve_are_the_same_color_space() {
    let old = described(Primaries::Srgb, TransferFunction::Srgb);
    let new = described(Primaries::Srgb, TransferFunction::CompoundPower24);
    assert_eq!(old.color_space(), new.color_space());
    assert_eq!(new.color_space(), Some(ColorSpace::SRGB));
}

#[test]
fn what_the_renderer_does_not_know_has_none() {
    for transfer in [
        TransferFunction::Hlg,
        TransferFunction::Bt1886,
        TransferFunction::Gamma28,
        TransferFunction::St428,
    ] {
        assert_eq!(
            described(Primaries::Srgb, transfer).color_space(),
            None,
            "{transfer:?}"
        );
    }
    for primaries in [
        Primaries::DciP3,
        Primaries::AdobeRgb,
        Primaries::Ntsc,
        Primaries::Cie1931Xyz,
    ] {
        let description = described(primaries, TransferFunction::Gamma22);
        assert_eq!(description.color_space(), None, "{primaries:?}");
    }
}

#[test]
fn primaries_that_are_not_named_have_none() {
    let mut custom = ImageDescription::srgb();
    custom.named_primaries = None;
    assert_eq!(custom.color_space(), None);
}

#[test]
fn srgb_content_on_an_hdr_output_has_its_white_at_the_white_of_that_output() {
    let conversion = ImageDescription::srgb()
        .conversion_to(&ImageDescription::hdr10())
        .unwrap();
    assert_eq!(conversion.sdr_white_nits(), 203.0);
    let white = conversion.apply([1.0; 3]);
    let expected = Transfer::Pq.from_linear(203.0 / PQ_PEAK_NITS);
    assert!(
        white.iter().all(|v| (v - expected).abs() < 1e-4),
        "{white:?} {expected}"
    );
}

#[test]
fn hdr_content_on_an_sdr_output_has_its_white_at_the_white_of_the_output() {
    let conversion = ImageDescription::hdr10()
        .conversion_to(&ImageDescription::srgb())
        .unwrap();
    assert_eq!(conversion.sdr_white_nits(), 203.0);
    let code = Transfer::Pq.from_linear(203.0 / PQ_PEAK_NITS);
    let white = conversion.apply([code; 3]);
    assert!(white.iter().all(|v| (v - 1.0).abs() < 1e-3), "{white:?}");
}

#[test]
fn the_same_description_on_the_output_changes_nothing() {
    for description in [ImageDescription::srgb(), ImageDescription::hdr10()] {
        let conversion = description.conversion_to(&description).unwrap();
        for rgb in [[0.2, 0.5, 0.8], [1.0; 3]] {
            let out = conversion.apply(rgb);
            assert!(
                out.iter().zip(rgb).all(|(a, b)| (a - b).abs() < 2e-4),
                "{rgb:?} {out:?}"
            );
        }
    }
}

#[test]
fn a_description_that_the_renderer_cannot_work_with_has_no_conversion_on_either_side() {
    let hlg = described(Primaries::Bt2020, TransferFunction::Hlg);
    assert!(hlg.conversion_to(&ImageDescription::srgb()).is_none());
    assert!(ImageDescription::srgb().conversion_to(&hlg).is_none());
}

#[test]
fn two_sdr_descriptions_use_the_white_of_the_content() {
    let p3 = described(Primaries::DisplayP3, TransferFunction::Gamma22);
    let conversion = p3.conversion_to(&ImageDescription::srgb()).unwrap();
    assert_eq!(conversion.sdr_white_nits(), 80.0);
    let white = conversion.apply([1.0; 3]);
    assert!(white.iter().all(|v| (v - 1.0).abs() < 1e-4), "{white:?}");
}
