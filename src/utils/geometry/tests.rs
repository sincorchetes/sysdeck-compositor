// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the geometry types

use super::{Logical, Rectangle, Size, Transform};

#[test]
fn transform_rect_ident() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 90));
    let transform = Transform::Normal;

    assert_eq!(rect, transform.transform_rect_in(rect, &size))
}

#[test]
fn transform_rect_90() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 90));
    let transform = Transform::_90;

    assert_eq!(
        Rectangle::new((30, 10).into(), (40, 30).into()),
        transform.transform_rect_in(rect, &size)
    )
}

#[test]
fn transform_rect_180() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 90));
    let transform = Transform::_180;

    assert_eq!(
        Rectangle::new((30, 30).into(), (30, 40).into()),
        transform.transform_rect_in(rect, &size)
    )
}

#[test]
fn transform_rect_270() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 90));
    let transform = Transform::_270;

    assert_eq!(
        Rectangle::new((20, 30).into(), (40, 30).into()),
        transform.transform_rect_in(rect, &size)
    )
}

#[test]
fn transform_rect_f() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 90));
    let transform = Transform::Flipped;

    assert_eq!(
        Rectangle::new((30, 20).into(), (30, 40).into()),
        transform.transform_rect_in(rect, &size)
    )
}

#[test]
fn transform_rect_f90() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 80));
    let transform = Transform::Flipped90;

    assert_eq!(
        Rectangle::new((20, 30).into(), (40, 30).into()),
        transform.transform_rect_in(rect, &size)
    )
}

#[test]
fn transform_rect_f180() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 90));
    let transform = Transform::Flipped180;

    assert_eq!(
        Rectangle::new((10, 30).into(), (30, 40).into()),
        transform.transform_rect_in(rect, &size)
    )
}

#[test]
fn transform_rect_f270() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let size = Size::from((70, 90));
    let transform = Transform::Flipped270;

    assert_eq!(
        Rectangle::new((20, 10).into(), (40, 30).into()),
        transform.transform_rect_in(rect, &size)
    )
}

#[test]
fn rectangle_contains_rect_itself() {
    let rect = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    assert!(rect.contains_rect(rect));
}

#[test]
fn rectangle_contains_rect_outside() {
    let first = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let second = Rectangle::<i32, Logical>::new((41, 61).into(), (30, 40).into());
    assert!(!first.contains_rect(second));
}

#[test]
fn rectangle_contains_rect_extends() {
    let first = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 40).into());
    let second = Rectangle::<i32, Logical>::new((10, 20).into(), (30, 45).into());
    assert!(!first.contains_rect(second));
}

#[test]
fn rectangle_subtract_full() {
    let outer = Rectangle::<i32, Logical>::from_size((100, 100).into());
    let inner = Rectangle::<i32, Logical>::new((-10, -10).into(), (1000, 1000).into());

    let rects = outer.subtract_rect(inner);
    assert_eq!(rects, vec![])
}

#[test]
fn rectangle_subtract_center_hole() {
    let outer = Rectangle::<i32, Logical>::from_size((100, 100).into());
    let inner = Rectangle::<i32, Logical>::new((10, 10).into(), (80, 80).into());

    let rects = outer.subtract_rect(inner);
    assert_eq!(
        rects,
        vec![
            // Top rect
            Rectangle::<i32, Logical>::from_size((100, 10).into()),
            // Left rect
            Rectangle::<i32, Logical>::new((0, 10).into(), (10, 80).into()),
            // Right rect
            Rectangle::<i32, Logical>::new((90, 10).into(), (10, 80).into()),
            // Bottom rect
            Rectangle::<i32, Logical>::new((0, 90).into(), (100, 10).into()),
        ]
    )
}

#[test]
fn rectangle_subtract_full_top() {
    let outer = Rectangle::<i32, Logical>::from_size((100, 100).into());
    let inner = Rectangle::<i32, Logical>::new((0, -20).into(), (100, 100).into());

    let rects = outer.subtract_rect(inner);
    assert_eq!(
        rects,
        vec![
            // Bottom rect
            Rectangle::<i32, Logical>::new((0, 80).into(), (100, 20).into()),
        ]
    )
}

#[test]
fn rectangle_subtract_full_bottom() {
    let outer = Rectangle::<i32, Logical>::from_size((100, 100).into());
    let inner = Rectangle::<i32, Logical>::new((0, 20).into(), (100, 100).into());

    let rects = outer.subtract_rect(inner);
    assert_eq!(
        rects,
        vec![
            // Top rect
            Rectangle::<i32, Logical>::from_size((100, 20).into()),
        ]
    )
}

#[test]
fn rectangle_subtract_full_left() {
    let outer = Rectangle::<i32, Logical>::from_size((100, 100).into());
    let inner = Rectangle::<i32, Logical>::new((-20, 0).into(), (100, 100).into());

    let rects = outer.subtract_rect(inner);
    assert_eq!(
        rects,
        vec![
            // Right rect
            Rectangle::<i32, Logical>::new((80, 0).into(), (20, 100).into()),
        ]
    )
}

#[test]
fn rectangle_subtract_full_right() {
    let outer = Rectangle::<i32, Logical>::from_size((100, 100).into());
    let inner = Rectangle::<i32, Logical>::new((20, 0).into(), (100, 100).into());

    let rects = outer.subtract_rect(inner);
    assert_eq!(
        rects,
        vec![
            // Left rect
            Rectangle::<i32, Logical>::from_size((20, 100).into()),
        ]
    )
}

#[test]
fn rectangle_subtract_rects_many_checks_all_rects() {
    let a = Rectangle::<i32, Logical>::new((0, 0).into(), (20, 2).into());
    let b = Rectangle::<i32, Logical>::new((2, 4).into(), (2, 2).into());
    let c = Rectangle::<i32, Logical>::new((4, 8).into(), (20, 2).into());
    let other = Rectangle::<i32, Logical>::from_size((10, 10).into());

    let rects = Rectangle::subtract_rects_many_in_place(vec![a, b, c], [other]);
    assert_eq!(rects.len(), 2);
    assert!(rects.contains(&Rectangle::new((10, 0).into(), (10, 2).into())));
    assert!(rects.contains(&Rectangle::new((10, 8).into(), (14, 2).into())));
}

#[test]
fn rectangle_overlaps_or_touches_top() {
    let top = Rectangle::<i32, Logical>::new((0, -24).into(), (800, 24).into());
    let main = Rectangle::<i32, Logical>::from_size((800, 600).into());
    assert!(main.overlaps_or_touches(top));
}

#[test]
fn rectangle_overlaps_or_touches_left() {
    let left = Rectangle::<i32, Logical>::new((-4, -24).into(), (4, 624).into());
    let main = Rectangle::<i32, Logical>::from_size((800, 600).into());
    assert!(main.overlaps_or_touches(left));
}

#[test]
fn rectangle_overlaps_or_touches_right() {
    let right = Rectangle::<i32, Logical>::new((800, -24).into(), (4, 624).into());
    let main = Rectangle::<i32, Logical>::from_size((800, 600).into());
    assert!(main.overlaps_or_touches(right));
}

#[test]
fn rectangle_no_overlap_top() {
    let top = Rectangle::<i32, Logical>::new((0, -24).into(), (800, 24).into());
    let main = Rectangle::<i32, Logical>::from_size((800, 600).into());
    assert!(!main.overlaps(top));
}

#[test]
fn rectangle_no_overlap_left() {
    let left = Rectangle::<i32, Logical>::new((-4, -24).into(), (4, 624).into());
    let main = Rectangle::<i32, Logical>::from_size((800, 600).into());
    assert!(!main.overlaps(left));
}

#[test]
fn rectangle_no_overlap_right() {
    let right = Rectangle::<i32, Logical>::new((800, -24).into(), (4, 624).into());
    let main = Rectangle::<i32, Logical>::from_size((800, 600).into());
    assert!(!main.overlaps(right));
}

#[test]
fn downscale_by_zero_saturates_instead_of_panicking() {
    use super::Coordinate;

    assert_eq!(Coordinate::downscale(7u32, 0), u32::MAX);
    assert_eq!(Coordinate::downscale(7i32, 0), i32::MAX);
    assert_eq!(Coordinate::downscale(-7i32, 0), i32::MIN);
    assert_eq!(Coordinate::downscale(0i32, 0), 0);
}

#[test]
fn downscale_of_the_minimum_by_minus_one_saturates() {
    use super::Coordinate;

    assert_eq!(Coordinate::downscale(i32::MIN, -1), i32::MAX);
    assert_eq!(Coordinate::downscale(-8i32, -2), 4);
    assert_eq!(Coordinate::downscale(9i32, 2), 4);
}

#[test]
fn size_sub_saturate_zero() {
    let bigger = Size::<_, Logical>::from((10, 10));
    let mut smaller = Size::<_, Logical>::from((5, 5));

    assert_eq!(smaller - bigger, Size::from((0, 0)));
    smaller -= bigger;
    assert_eq!(smaller, Size::from((0, 0)));
}
