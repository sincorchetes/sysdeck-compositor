// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the extra pixels around a rectangle

use super::{FrameExtents, Logical, Physical, Rectangle};

type E = FrameExtents<i32, Logical>;
type R = Rectangle<i32, Logical>;

#[test]
fn extents_are_equal_only_when_all_four_sides_are() {
    let extents = E::new(1, 2, 3, 4);
    assert_eq!(extents, E::new(1, 2, 3, 4));
    assert_ne!(extents, E::new(9, 2, 3, 4));
    assert_ne!(extents, E::new(1, 9, 3, 4));
    assert_ne!(extents, E::new(1, 2, 9, 4));
    assert_ne!(extents, E::new(1, 2, 3, 9));
    assert_eq!(E::default(), E::new(0, 0, 0, 0));
}

#[test]
fn debug_output_names_every_side() {
    let text = format!("{:?}", E::new(1, 2, 3, 4));
    assert!(text.contains("FrameExtents"));
    for side in ["left: 1", "right: 2", "top: 3", "bottom: 4"] {
        assert!(text.contains(side), "{text} lacks {side}");
    }
}

#[test]
fn extents_convert_to_floats_and_back_by_rounding() {
    let floats = E::new(1, 2, 3, 4).to_f64();
    assert_eq!(floats, FrameExtents::<f64, Logical>::new(1.0, 2.0, 3.0, 4.0));

    let rounded: E = FrameExtents::<f64, Logical>::new(1.4, 1.5, -1.5, 2.6).to_i32_round();
    assert_eq!(rounded, E::new(1, 2, -2, 3));
}

#[test]
fn physical_extents_downscale_to_logical_per_axis() {
    let physical = FrameExtents::<i32, Physical>::new(10, 20, 30, 40);
    assert_eq!(physical.to_logical((2, 10)), E::new(5, 10, 3, 4));
    assert_eq!(physical.to_logical(5), E::new(2, 4, 6, 8));
}

#[test]
fn adding_extents_grows_the_rectangle_on_every_side() {
    let rect = R::new((100, 200).into(), (50, 60).into());
    assert_eq!(
        rect + E::new(1, 2, 3, 4),
        R::new((99, 197).into(), (53, 67).into())
    );
}

#[test]
fn subtracting_extents_shrinks_the_rectangle_and_stops_at_zero() {
    let rect = R::new((100, 200).into(), (50, 60).into());
    assert_eq!(
        rect - E::new(1, 2, 3, 4),
        R::new((101, 203).into(), (47, 53).into())
    );
    assert_eq!(
        rect - E::new(40, 40, 40, 40),
        R::new((140, 240).into(), (0, 0).into())
    );
}

#[test]
fn negative_extents_cannot_make_a_negative_size() {
    let rect = R::new((0, 0).into(), (5, 5).into());
    assert_eq!(
        rect + E::new(-10, 0, -10, 0),
        R::new((10, 10).into(), (0, 0).into())
    );
}
