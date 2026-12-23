// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The small helpers of the compositor: the transforms and the version of the nvidia driver

use super::helpers::*;
use super::*;

const ALL: [Transform; 8] = [
    Transform::Normal,
    Transform::_90,
    Transform::_180,
    Transform::_270,
    Transform::Flipped,
    Transform::Flipped90,
    Transform::Flipped180,
    Transform::Flipped270,
];

#[test]
fn an_element_that_is_not_turned_takes_the_transform_of_the_output() {
    for output in ALL {
        assert_eq!(
            apply_output_transform(Transform::Normal, output),
            output,
            "{output:?}"
        );
    }
}

#[test]
fn a_rotation_of_the_element_against_a_rotation_of_the_output_gives_the_opposite_turn() {
    let turns = [
        Transform::Normal,
        Transform::_90,
        Transform::_180,
        Transform::_270,
    ];

    for (element, expected) in turns.into_iter().zip([
        [
            Transform::Normal,
            Transform::_90,
            Transform::_180,
            Transform::_270,
        ],
        [
            Transform::_270,
            Transform::Normal,
            Transform::_90,
            Transform::_180,
        ],
        [
            Transform::_180,
            Transform::_270,
            Transform::Normal,
            Transform::_90,
        ],
        [
            Transform::_90,
            Transform::_180,
            Transform::_270,
            Transform::Normal,
        ],
    ]) {
        let given: Vec<_> = turns
            .into_iter()
            .map(|output| apply_output_transform(element, output))
            .collect();

        assert_eq!(given, expected, "{element:?}");
    }
}

#[test]
fn a_flip_against_the_same_flip_or_a_half_turn_gives_the_expected_transform() {
    assert_eq!(
        apply_output_transform(Transform::Flipped, Transform::Flipped),
        Transform::Normal
    );
    assert_eq!(
        apply_output_transform(Transform::Flipped, Transform::Normal),
        Transform::Flipped
    );
    assert_eq!(
        apply_output_transform(Transform::Flipped, Transform::_180),
        Transform::Flipped180
    );
    assert_eq!(
        apply_output_transform(Transform::Flipped180, Transform::_180),
        Transform::Flipped
    );
    assert_eq!(
        apply_output_transform(Transform::Flipped180, Transform::Flipped180),
        Transform::Normal
    );
    assert_eq!(
        apply_output_transform(Transform::_180, Transform::Flipped),
        Transform::Flipped180
    );
}

#[test]
fn a_buffer_that_is_not_a_wayland_one_keeps_the_transform_of_the_element() {
    let solid = UnderlyingStorage::SolidColor(Color32F::new(0.0, 0.0, 0.0, 1.0));

    for transform in ALL {
        assert_eq!(
            apply_underlying_storage_transform(transform, &solid),
            transform,
            "{transform:?}"
        );
    }
}

#[test]
fn a_version_is_its_three_numbers() {
    assert_eq!(parse_version("550.54.14\n"), Some((550, 54, 14)));
    assert_eq!(
        parse_version("1.2.3.4"),
        Some((1, 2, 3)),
        "what follows the third is left out"
    );
    assert_eq!(parse_version("0.0.0"), Some((0, 0, 0)));
}

#[test]
fn a_version_that_is_not_three_numbers_is_none() {
    for version in ["", "550", "550.54", "a.b.c", "550.54.x", "-1.2.3", "1..3"] {
        assert_eq!(parse_version(version), None, "{version:?}");
    }
}

#[test]
fn the_version_of_the_driver_is_the_one_of_its_file_or_none() {
    let from_file = std::fs::read_to_string("/sys/module/nvidia_drm/version")
        .ok()
        .and_then(|version| parse_version(&version));

    assert_eq!(nvidia_drm_version(), from_file);
}
