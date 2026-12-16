// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the transforms and of the conversions between coordinate spaces

use super::{Buffer, Logical, Physical, Point, Rectangle, Size, Transform};

pub(super) const ALL: [Transform; 8] = [
    Transform::Normal,
    Transform::_90,
    Transform::_180,
    Transform::_270,
    Transform::Flipped,
    Transform::Flipped90,
    Transform::Flipped180,
    Transform::Flipped270,
];

/// The transforms whose `invert` really is the inverse
pub(super) const INVERTIBLE: [Transform; 6] = [
    Transform::Normal,
    Transform::_90,
    Transform::_180,
    Transform::_270,
    Transform::Flipped,
    Transform::Flipped180,
];

type P = Point<i32, Logical>;
type S = Size<i32, Logical>;
type R = Rectangle<i32, Logical>;

#[test]
fn the_default_transform_is_normal() {
    assert_eq!(Transform::default(), Transform::Normal);
}

#[test]
fn only_the_flipped_transforms_are_flipped() {
    let flipped: Vec<_> = ALL.iter().map(Transform::flipped).collect();
    assert_eq!(flipped, [false, false, false, false, true, true, true, true]);
}

#[test]
fn the_angle_of_each_transform() {
    let degrees: Vec<_> = ALL.iter().map(Transform::degrees).collect();
    assert_eq!(degrees, [0, 90, 180, 270, 0, 90, 180, 270]);
}

#[test]
fn inverting_twice_gives_the_transform_back() {
    for transform in ALL {
        assert_eq!(transform.invert().invert(), transform);
    }
    assert_eq!(Transform::_90.invert(), Transform::_270);
    assert_eq!(Transform::_270.invert(), Transform::_90);
    assert_eq!(Transform::Flipped90.invert(), Transform::Flipped270);
    assert_eq!(Transform::Flipped270.invert(), Transform::Flipped90);
    assert_eq!(Transform::_180.invert(), Transform::_180);
    assert_eq!(Transform::Flipped.invert(), Transform::Flipped);
}

#[test]
fn quarter_turns_swap_the_sides_of_a_size() {
    let size = S::new(3, 7);
    for transform in ALL {
        let swapped = transform.degrees() % 180 == 90;
        let expected = if swapped { S::new(7, 3) } else { size };
        assert_eq!(transform.transform_size(size), expected, "{transform:?}");
    }
}

#[test]
fn a_point_is_transformed_inside_an_area() {
    let area = S::new(70, 90);
    let point = P::new(10, 20);
    let expected = [
        P::new(10, 20),
        P::new(70, 10),
        P::new(60, 70),
        P::new(20, 60),
        P::new(60, 20),
        P::new(20, 10),
        P::new(10, 70),
        P::new(70, 60),
    ];
    for (transform, expected) in ALL.into_iter().zip(expected) {
        assert_eq!(
            transform.transform_point_in(point, &area),
            expected,
            "{transform:?}"
        );
    }
}

#[test]
fn a_transformed_rectangle_has_the_corners_of_the_transformed_points() {
    let area = S::new(70, 90);
    let rect = R::new((10, 20).into(), (30, 40).into());
    for transform in INVERTIBLE {
        let a = transform.transform_point_in(rect.loc, &area);
        let b = transform.transform_point_in(rect.loc + rect.size, &area);
        let expected = R::bounding_box([a, b]);
        assert_eq!(
            transform.transform_rect_in(rect, &area),
            expected,
            "{transform:?}"
        );
    }
}

#[test]
#[ignore = "bug: for Flipped90 and Flipped270 the rectangle and the point transforms give different results"]
fn the_rectangle_and_the_point_transforms_agree_for_flipped_quarter_turns() {
    let area = S::new(70, 90);
    let rect = R::new((10, 20).into(), (30, 40).into());
    for transform in [Transform::Flipped90, Transform::Flipped270] {
        let a = transform.transform_point_in(rect.loc, &area);
        let b = transform.transform_point_in(rect.loc + rect.size, &area);
        assert_eq!(
            transform.transform_rect_in(rect, &area),
            R::bounding_box([a, b]),
            "{transform:?}"
        );
    }
}

#[test]
#[ignore = "bug: invert maps Flipped90 to Flipped270 and back, but they are not inverses of each other"]
fn inverting_a_flipped_quarter_turn_undoes_it() {
    let area = S::new(70, 90);
    let point = P::new(10, 20);
    for transform in [Transform::Flipped90, Transform::Flipped270] {
        let moved = transform.transform_point_in(point, &area);
        let back = transform
            .invert()
            .transform_point_in(moved, &transform.transform_size(area));
        assert_eq!(back, point, "{transform:?}");
    }
}

#[test]
fn a_logical_point_becomes_a_buffer_point_and_back() {
    let area = S::new(70, 90);
    let point = P::new(10, 20);
    for transform in INVERTIBLE {
        let buffer = point.to_buffer(2, transform, &area);
        let buffer_area: Size<i32, Buffer> = area.to_buffer(2, transform);
        assert_eq!(
            buffer.to_logical(2, transform, &buffer_area),
            point,
            "{transform:?}"
        );
    }
}

#[test]
fn a_buffer_point_is_scaled_after_the_transform() {
    let area = S::new(70, 90);
    let buffer = P::new(10, 20).to_buffer(2, Transform::_90, &area);
    assert_eq!(buffer, Point::<i32, Buffer>::new(140, 20));
}

#[test]
fn a_logical_rectangle_becomes_a_buffer_rectangle_and_back() {
    let area = S::new(70, 90);
    let rect = R::new((10, 20).into(), (30, 40).into());
    for transform in INVERTIBLE {
        let buffer = rect.to_buffer(3, transform, &area);
        let buffer_area: Size<i32, Buffer> = area.to_buffer(3, transform);
        assert_eq!(
            buffer.to_logical(3, transform, &buffer_area),
            rect,
            "{transform:?}"
        );
    }
}

#[test]
fn a_buffer_size_is_scaled_and_turned() {
    let size = S::new(30, 40);
    assert_eq!(
        size.to_buffer(2, Transform::Normal),
        Size::<i32, Buffer>::new(60, 80)
    );
    assert_eq!(
        size.to_buffer(2, Transform::_90),
        Size::<i32, Buffer>::new(80, 60)
    );
    let back = Size::<i32, Buffer>::new(80, 60).to_logical(2, Transform::_90);
    assert_eq!(back, size);
}

#[test]
fn logical_and_physical_convert_with_an_integer_scale() {
    let point = P::new(3, -4);
    assert_eq!(point.to_physical(2), Point::<i32, Physical>::new(6, -8));
    assert_eq!(point.to_physical(2).to_logical(2), point);

    let size = S::new(3, 4);
    assert_eq!(size.to_physical((2, 3)), Size::<i32, Physical>::new(6, 12));
    assert_eq!(size.to_physical(2).to_logical(2), size);

    let rect = R::new((1, 2).into(), (3, 4).into());
    assert_eq!(
        rect.to_physical(2),
        Rectangle::<i32, Physical>::new((2, 4).into(), (6, 8).into())
    );
    assert_eq!(rect.to_physical(2).to_logical(2), rect);
}

#[test]
fn precise_conversions_round_ceil_and_floor_the_scaled_values() {
    let point = P::new(3, 5);
    assert_eq!(
        point.to_physical_precise_round::<f64, i32>(1.5),
        Point::<i32, Physical>::new(5, 8)
    );
    assert_eq!(
        point.to_physical_precise_ceil::<f64, i32>(1.5),
        Point::<i32, Physical>::new(5, 8)
    );
    assert_eq!(
        point.to_physical_precise_floor::<f64, i32>(1.5),
        Point::<i32, Physical>::new(4, 7)
    );

    let size = S::new(3, 5);
    assert_eq!(
        size.to_physical_precise_round::<f64, i32>(1.5),
        Size::<i32, Physical>::new(5, 8)
    );
    assert_eq!(
        size.to_physical_precise_ceil::<f64, i32>(1.5),
        Size::<i32, Physical>::new(5, 8)
    );
    assert_eq!(
        size.to_physical_precise_floor::<f64, i32>(1.5),
        Size::<i32, Physical>::new(4, 7)
    );
}

#[test]
fn precise_rectangles_are_rounded_inwards_or_outwards() {
    let rect = R::new((1, 1).into(), (3, 3).into());
    let scale = 1.5;
    // exact: location (1.5, 1.5), far corner (6.0, 6.0)
    assert_eq!(
        rect.to_physical_precise_round::<f64, i32>(scale),
        Rectangle::<i32, Physical>::new((2, 2).into(), (5, 5).into())
    );
    assert_eq!(
        rect.to_physical_precise_down::<f64, i32>(scale),
        Rectangle::<i32, Physical>::new((2, 2).into(), (4, 4).into())
    );
    assert_eq!(
        rect.to_physical_precise_up::<f64, i32>(scale),
        Rectangle::<i32, Physical>::new((1, 1).into(), (5, 5).into())
    );
}

#[test]
#[cfg(feature = "wayland_frontend")]
fn the_wayland_transform_has_the_protocol_value_of_each_transform() {
    use wayland_server::protocol::wl_output::Transform as WlTransform;

    let values: Vec<u32> = ALL
        .iter()
        .map(|transform| u32::from(WlTransform::from(*transform)))
        .collect();
    assert_eq!(values, [0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
#[ignore = "bug: rounding a rectangle inwards when no whole pixel is inside builds a negative size (panics in debug)"]
fn a_rectangle_with_no_whole_pixel_inside_rounds_down_to_an_empty_one() {
    let rect = R::new((1, 1).into(), (1, 1).into());
    let down: Rectangle<i32, Physical> = rect.to_physical_precise_down(0.2);
    assert!(down.is_empty());
}
