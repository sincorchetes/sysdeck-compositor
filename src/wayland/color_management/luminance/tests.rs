// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use wayland_protocols::wp::color_management::v1::server::wp_color_manager_v1::Primaries;

use super::*;
use crate::wayland::color_management::ImageDescription;

#[test]
fn the_defaults_are_those_the_protocol_names() {
    // the minimum is in units of 0.0001 cd/m²
    assert_eq!(
        Luminance::SRGB,
        Luminance {
            min: 2000,
            max: 80,
            reference: 80
        }
    );
    assert_eq!(
        Luminance::BT1886,
        Luminance {
            min: 100,
            max: 100,
            reference: 100
        }
    );
    assert_eq!(
        Luminance::PQ,
        Luminance {
            min: 50,
            max: 10_000,
            reference: 203
        }
    );
    assert_eq!(
        Luminance::HLG,
        Luminance {
            min: 50,
            max: 1000,
            reference: 203
        }
    );
}

#[test]
fn a_transfer_function_that_the_protocol_names_a_luminance_for_gets_it() {
    assert_eq!(Luminance::for_transfer(TransferFunction::St2084Pq), Luminance::PQ);
    assert_eq!(Luminance::for_transfer(TransferFunction::Hlg), Luminance::HLG);
    assert_eq!(
        Luminance::for_transfer(TransferFunction::Bt1886),
        Luminance::BT1886
    );
}

#[test]
fn any_other_transfer_function_is_taken_as_srgb() {
    for transfer in [
        TransferFunction::Gamma22,
        TransferFunction::CompoundPower24,
        TransferFunction::Srgb,
        TransferFunction::ExtLinear,
        TransferFunction::Gamma28,
    ] {
        assert_eq!(Luminance::for_transfer(transfer), Luminance::SRGB, "{transfer:?}");
    }
}

#[test]
fn a_named_description_has_the_luminance_of_its_transfer_function() {
    let hdr = ImageDescription::named(Primaries::Bt2020, TransferFunction::St2084Pq);
    assert_eq!(hdr.luminance, Luminance::PQ);
    let hlg = ImageDescription::named(Primaries::Bt2020, TransferFunction::Hlg);
    assert_eq!(hlg.luminance, Luminance::HLG);
    let srgb = ImageDescription::srgb();
    assert_eq!(srgb.luminance, Luminance::SRGB);
}

#[test]
fn hdr10_is_bt2020_with_pq_and_is_not_srgb() {
    let hdr10 = ImageDescription::hdr10();
    assert_eq!(hdr10.named_primaries, Some(Primaries::Bt2020));
    assert_eq!(hdr10.transfer, TransferFunction::St2084Pq);
    assert_eq!(
        hdr10,
        ImageDescription::named(Primaries::Bt2020, TransferFunction::St2084Pq)
    );
    assert_ne!(hdr10.identity(), ImageDescription::srgb().identity());
}
