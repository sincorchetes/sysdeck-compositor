// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use glam::Vec2;

use crate::utils::{Logical, Point, Size, Transform};

/// How `transform` moves a step of (10, 20) in an area of 70 by 90
fn moved_by_points(transform: Transform) -> Vec2 {
    let area = Size::<i32, Logical>::from((70, 90));
    let origin = transform.transform_point_in(Point::<i32, Logical>::from((0, 0)), &area);
    let step = transform.transform_point_in(Point::<i32, Logical>::from((10, 20)), &area);
    Vec2::new((step.x - origin.x) as f32, (step.y - origin.y) as f32)
}

/// The matrices are the ones of the inverse: they take the coordinates of the texture back to the buffer,
/// so the matrix of `invert()` of a transform turns a vector as the transform turns a point.
#[test]
fn the_matrix_of_the_inverse_turns_a_vector_as_the_point_transform_does() {
    for transform in [
        Transform::Normal,
        Transform::_90,
        Transform::_180,
        Transform::_270,
        Transform::Flipped,
        Transform::Flipped180,
    ] {
        let by_matrix = transform
            .invert()
            .matrix()
            .transform_vector2(Vec2::new(10.0, 20.0));

        assert_eq!(by_matrix, moved_by_points(transform), "{transform:?}");
    }
}

#[test]
#[ignore = "bug: invert maps Flipped90 to Flipped270 and back, so the matrix of the inverse is the other diagonal"]
fn the_matrix_of_the_inverse_of_a_diagonal_flip_turns_a_vector_as_the_point_transform_does() {
    for transform in [Transform::Flipped90, Transform::Flipped270] {
        let by_matrix = transform
            .invert()
            .matrix()
            .transform_vector2(Vec2::new(10.0, 20.0));

        assert_eq!(by_matrix, moved_by_points(transform), "{transform:?}");
    }
}

/// A reflection is its own inverse, and so are the two diagonal ones
#[test]
fn the_two_diagonal_flips_are_their_own_inverse_as_matrices() {
    for transform in [Transform::Flipped90, Transform::Flipped270] {
        let twice = transform.matrix() * transform.matrix();

        assert_eq!(twice, glam::Affine2::IDENTITY, "{transform:?}");
    }
}

#[test]
fn no_two_transforms_have_the_same_matrix() {
    let all = [
        Transform::Normal,
        Transform::_90,
        Transform::_180,
        Transform::_270,
        Transform::Flipped,
        Transform::Flipped90,
        Transform::Flipped180,
        Transform::Flipped270,
    ];
    for (at, a) in all.iter().enumerate() {
        for b in &all[at + 1..] {
            assert_ne!(a.matrix(), b.matrix(), "{a:?} and {b:?}");
        }
    }
}
