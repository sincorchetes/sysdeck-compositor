// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

const ALL: [Primaries; 3] = [Primaries::SRGB, Primaries::BT2020, Primaries::DISPLAY_P3];

fn assert_matrix(actual: [[f32; 3]; 3], expected: [[f32; 3]; 3], tolerance: f32) {
    for (row, (a, e)) in actual.iter().zip(&expected).enumerate() {
        for (column, (a, e)) in a.iter().zip(e).enumerate() {
            assert!(
                (a - e).abs() <= tolerance,
                "[{row}][{column}]: {a} is not {e}\n{actual:?}"
            );
        }
    }
}

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[test]
fn srgb_goes_to_xyz_as_the_standard_says() {
    assert_matrix(
        Primaries::SRGB.to_xyz().unwrap(),
        [
            [0.4124, 0.3576, 0.1805],
            [0.2126, 0.7152, 0.0722],
            [0.0193, 0.1192, 0.9505],
        ],
        1e-3,
    );
}

#[test]
fn srgb_goes_to_bt2020_as_the_standard_says() {
    assert_matrix(
        Primaries::SRGB.matrix_to(&Primaries::BT2020).unwrap(),
        [
            [0.6274, 0.3293, 0.0433],
            [0.0691, 0.9195, 0.0114],
            [0.0164, 0.0880, 0.8956],
        ],
        1e-3,
    );
}

#[test]
fn display_p3_goes_to_srgb_as_the_standard_says() {
    assert_matrix(
        Primaries::DISPLAY_P3.matrix_to(&Primaries::SRGB).unwrap(),
        [
            [1.2249, -0.2247, 0.0],
            [-0.0420, 1.0419, 0.0],
            [-0.0197, -0.0786, 1.0979],
        ],
        1e-3,
    );
}

#[test]
fn the_same_primaries_change_nothing() {
    for primaries in ALL {
        assert_matrix(primaries.matrix_to(&primaries).unwrap(), IDENTITY, 1e-6);
    }
}

#[test]
fn white_stays_white_between_any_two_sets() {
    for from in ALL {
        for to in ALL {
            let matrix = from.matrix_to(&to).unwrap();
            for row in matrix {
                let sum: f32 = row.iter().sum();
                assert!((sum - 1.0).abs() <= 1e-5, "{from:?} to {to:?}: {matrix:?}");
            }
        }
    }
}

#[test]
fn going_there_and_back_changes_nothing() {
    for from in ALL {
        for to in ALL {
            let there = from.matrix_to(&to).unwrap();
            let back = to.matrix_to(&from).unwrap();
            let product = multiply(&there.map(|r| r.map(f64::from)), &back.map(|r| r.map(f64::from)));
            assert_matrix(product.map(|r| r.map(|v| v as f32)), IDENTITY, 1e-5);
        }
    }
}

#[test]
fn white_points_that_differ_need_an_adaptation_that_is_not_done() {
    let warm = Primaries {
        white: [0.3457, 0.3585], // D50
        ..Primaries::SRGB
    };
    assert_eq!(warm.matrix_to(&Primaries::SRGB), None);
    assert_eq!(Primaries::SRGB.matrix_to(&warm), None);
    assert!(
        warm.to_xyz().is_some(),
        "on its own it is a fine set of primaries"
    );
}

#[test]
fn primaries_that_make_no_triangle_are_refused() {
    let line = Primaries {
        rgb: [[0.3, 0.3], [0.4, 0.4], [0.5, 0.5]],
        white: D65,
    };
    assert_eq!(line.to_xyz(), None);
    assert_eq!(line.matrix_to(&Primaries::SRGB), None);
    assert_eq!(Primaries::SRGB.matrix_to(&line), None);

    let no_height = Primaries {
        rgb: [[0.3, 0.0], [0.3, 0.6], [0.15, 0.06]],
        white: D65,
    };
    assert_eq!(no_height.to_xyz(), None);
    let no_white = Primaries {
        white: [0.3, 0.0],
        ..Primaries::SRGB
    };
    assert_eq!(no_white.to_xyz(), None);
}

#[test]
fn a_matrix_can_be_inverted_only_if_it_has_a_determinant() {
    assert_eq!(invert(&[[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [1.0, 0.0, 1.0]]), None);
    assert_eq!(invert(&[[f64::NAN; 3]; 3]), None);
    let inverse = invert(&[[2.0, 0.0, 0.0], [0.0, 4.0, 0.0], [0.0, 0.0, 8.0]]).unwrap();
    assert_eq!(inverse, [[0.5, 0.0, 0.0], [0.0, 0.25, 0.0], [0.0, 0.0, 0.125]]);
}

#[test]
fn a_determinant_just_at_the_limit_is_still_a_matrix_that_can_be_inverted() {
    let inverse = invert(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1e-12]]).unwrap();
    assert_eq!(inverse[0][0], 1.0);
    assert!((inverse[2][2] - 1e12).abs() < 1.0);
}
