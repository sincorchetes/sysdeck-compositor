// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

const ALL: [Transfer; 4] = [Transfer::Linear, Transfer::Srgb, Transfer::Gamma22, Transfer::Pq];

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn srgb_is_linear_near_black_and_a_power_above() {
    assert!(close(Transfer::Srgb.to_linear(0.5), 0.2140, 1e-4));
    assert!(close(Transfer::Srgb.to_linear(0.04), 0.04 / 12.92, 1e-7));
    assert!(close(Transfer::Srgb.from_linear(0.2140), 0.5, 1e-3));
    assert!(close(Transfer::Srgb.from_linear(0.003), 0.003 * 12.92, 1e-6));
}

#[test]
fn srgb_has_no_step_where_its_two_pieces_meet() {
    let below = Transfer::Srgb.to_linear(0.04045 - 1e-6);
    let above = Transfer::Srgb.to_linear(0.04045 + 1e-6);
    assert!(close(below, above, 1e-6), "{below} {above}");
    let below = Transfer::Srgb.from_linear(0.0031308 - 1e-7);
    let above = Transfer::Srgb.from_linear(0.0031308 + 1e-7);
    assert!(close(below, above, 1e-5), "{below} {above}");
}

#[test]
fn gamma22_is_a_power_of_two_point_two() {
    assert!(close(Transfer::Gamma22.to_linear(0.5), 0.217_638, 1e-5));
    assert!(close(Transfer::Gamma22.from_linear(0.217_638), 0.5, 1e-4));
}

#[test]
fn pq_has_the_known_codes_of_the_standard_luminances() {
    let code = |nits: f32| Transfer::Pq.from_linear(nits / PQ_PEAK_NITS);
    assert!(close(code(0.0), 0.0, 1e-6));
    assert!(close(code(100.0), 0.508, 2e-3), "{}", code(100.0));
    assert!(close(code(203.0), 0.581, 2e-3), "{}", code(203.0));
    assert!(close(code(1000.0), 0.752, 2e-3), "{}", code(1000.0));
    assert!(close(code(10_000.0), 1.0, 1e-5));
}

#[test]
fn pq_has_its_peak_at_the_top_of_the_range() {
    assert!(close(Transfer::Pq.to_linear(1.0), 1.0, 1e-4));
    assert_eq!(Transfer::Pq.to_linear(0.0), 0.0);
    assert_eq!(
        Transfer::Pq.from_linear(5.0),
        Transfer::Pq.from_linear(1.0),
        "light above the peak is cut to it"
    );
}

#[test]
fn what_goes_to_light_comes_back_the_same() {
    for transfer in ALL {
        for step in 0..=255 {
            let value = step as f32 / 255.0;
            let back = transfer.from_linear(transfer.to_linear(value));
            assert!(close(back, value, 2e-4), "{transfer:?} {value} -> {back}");
        }
    }
}

#[test]
fn light_goes_to_a_code_and_back_the_same() {
    for transfer in ALL {
        for light in [1e-4, 1e-3, 0.01, 0.1, 0.5, 1.0] {
            let back = transfer.to_linear(transfer.from_linear(light));
            assert!(
                close(back, light, light * 2e-3 + 1e-6),
                "{transfer:?} {light} -> {back}"
            );
        }
    }
}

#[test]
fn a_brighter_light_never_gets_a_lower_code() {
    for transfer in ALL {
        let mut last = -1.0;
        for step in 0..=1000 {
            let code = transfer.from_linear(step as f32 / 1000.0);
            assert!(code >= last, "{transfer:?} at {step}");
            last = code;
        }
    }
}

#[test]
fn what_is_not_a_light_is_black() {
    for transfer in ALL {
        for value in [-1.0, f32::NEG_INFINITY, f32::NAN] {
            assert_eq!(transfer.to_linear(value), 0.0, "{transfer:?} {value}");
            assert_eq!(transfer.from_linear(value), 0.0, "{transfer:?} {value}");
        }
    }
}

#[test]
fn infinite_light_does_not_make_nan() {
    for transfer in ALL {
        assert!(!transfer.to_linear(f32::INFINITY).is_nan(), "{transfer:?}");
        assert!(!transfer.from_linear(f32::INFINITY).is_nan(), "{transfer:?}");
    }
}
