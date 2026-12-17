// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Properties of the geometry types, checked over many generated values

use proptest::prelude::*;

use super::tests_transform::{ALL, INVERTIBLE};
use super::{Buffer, Logical, Physical, Point, Rectangle, Size, Transform};

type P = Point<i32, Logical>;
type S = Size<i32, Logical>;
type R = Rectangle<i32, Logical>;

/// Small values: the plain arithmetic of the transforms cannot overflow
fn small() -> impl Strategy<Value = i32> {
    -5_000..5_000
}

fn small_size() -> impl Strategy<Value = i32> {
    0..5_000
}

fn small_rect() -> impl Strategy<Value = R> {
    (small(), small(), small_size(), small_size())
        .prop_map(|(x, y, w, h)| R::new((x, y).into(), (w, h).into()))
}

/// Any value of the type: operations on it have to saturate
fn any_rect() -> impl Strategy<Value = R> {
    (any::<i32>(), any::<i32>(), 0..=i32::MAX, 0..=i32::MAX)
        .prop_map(|(x, y, w, h)| R::new((x, y).into(), (w, h).into()))
}

fn any_transform() -> impl Strategy<Value = Transform> {
    proptest::sample::select(ALL.to_vec())
}

fn invertible_transform() -> impl Strategy<Value = Transform> {
    proptest::sample::select(INVERTIBLE.to_vec())
}

fn area_around(rect: R) -> S {
    S::new(rect.loc.x.max(0) + rect.size.w, rect.loc.y.max(0) + rect.size.h)
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_intersection_is_in_both_rectangles_and_does_not_depend_on_the_order(
        a in small_rect(), b in small_rect()
    ) {
        let ab = a.intersection(b);
        prop_assert_eq!(ab, b.intersection(a));
        prop_assert_eq!(ab.is_some(), a.overlaps(b));
        if let Some(shared) = ab {
            prop_assert!(a.contains_rect(shared));
            prop_assert!(b.contains_rect(shared));
            // a rectangle with no area inside the other still "overlaps" it, with an empty intersection
            if !a.is_empty() && !b.is_empty() {
                prop_assert!(!shared.is_empty());
            }
        }
    }

    #[test]
    fn overlapping_implies_touching_and_both_are_symmetric(a in small_rect(), b in small_rect()) {
        prop_assert_eq!(a.overlaps(b), b.overlaps(a));
        prop_assert_eq!(a.overlaps_or_touches(b), b.overlaps_or_touches(a));
        prop_assert!(!a.overlaps(b) || a.overlaps_or_touches(b));
    }

    #[test]
    fn a_rectangle_contains_a_point_when_a_unit_rectangle_there_is_inside_it(
        rect in small_rect(), x in small(), y in small()
    ) {
        let unit = R::new((x, y).into(), (1, 1).into());
        prop_assert_eq!(rect.contains((x, y)), rect.contains_rect(unit));
    }

    #[test]
    fn the_merge_contains_both_rectangles_and_is_symmetric(a in small_rect(), b in small_rect()) {
        let merged = a.merge(b);
        prop_assert_eq!(merged, b.merge(a));
        prop_assert!(merged.contains_rect(a));
        prop_assert!(merged.contains_rect(b));
        prop_assert_eq!(merged.merge(a), merged);
    }

    #[test]
    fn subtracting_leaves_disjoint_pieces_that_make_up_the_difference(
        a in small_rect(), b in small_rect()
    ) {
        // rectangles with no area are left out: they are returned as they are (see the tests of the empty ones)
        prop_assume!(!a.is_empty() && !b.is_empty());
        let pieces = a.subtract_rect(b);
        let area = |r: &R| i64::from(r.size.w) * i64::from(r.size.h);
        let shared = a.intersection(b).map(|r| area(&r)).unwrap_or(0);
        prop_assert_eq!(pieces.iter().map(area).sum::<i64>(), area(&a) - shared);
        for (index, piece) in pieces.iter().enumerate() {
            prop_assert!(!piece.is_empty());
            prop_assert!(a.contains_rect(*piece));
            prop_assert!(!piece.overlaps(b));
            for other in &pieces[index + 1..] {
                prop_assert!(!piece.overlaps(*other));
            }
        }
    }

    #[test]
    fn operations_on_any_rectangles_saturate_and_never_panic(a in any_rect(), b in any_rect()) {
        let _ = (a.overlaps(b), a.overlaps_or_touches(b), a.contains_rect(b));
        let _ = a.contains((i32::MAX, i32::MIN));
        let _ = a.intersection(b);
        let _ = a.merge(b);
        let _ = a.subtract_rect(b);
        let _ = R::bounding_box([a.loc, b.loc + b.size]);
    }

    #[test]
    fn upscaling_then_downscaling_by_an_integer_scale_is_the_identity(
        rect in small_rect(), scale in 1..64i32
    ) {
        prop_assert_eq!(rect.upscale(scale).downscale(scale), rect);
        let physical: Rectangle<i32, Physical> = rect.to_physical(scale);
        prop_assert_eq!(physical.to_logical(scale), rect);
    }

    #[test]
    fn the_inward_rounding_is_inside_the_exact_rectangle_and_the_outward_contains_it(
        x in small(), y in small(), w in 1..5_000i32, h in 1..5_000i32, scale in 1.0f64..8.0
    ) {
        let rect = R::new((x, y).into(), (w, h).into());
        let exact: Rectangle<f64, Physical> = rect.to_f64().to_physical(scale);
        let down: Rectangle<i32, Physical> = rect.to_physical_precise_down(scale);
        let up: Rectangle<i32, Physical> = rect.to_physical_precise_up(scale);
        prop_assert!(exact.contains_rect(down.to_f64()));
        prop_assert!(up.to_f64().contains_rect(exact));
    }

    #[test]
    fn rounding_a_float_is_between_its_floor_and_its_ceil(x in -1e6f64..1e6, y in -1e6f64..1e6) {
        let point = Point::<f64, Logical>::new(x, y);
        let (floor, round, ceil) = (
            point.to_i32_floor::<i32>(),
            point.to_i32_round::<i32>(),
            point.to_i32_ceil::<i32>(),
        );
        prop_assert!(floor.x <= round.x && round.x <= ceil.x && ceil.x - floor.x <= 1);
        prop_assert!(floor.y <= round.y && round.y <= ceil.y && ceil.y - floor.y <= 1);
    }

    #[test]
    fn the_inverse_transform_undoes_a_transform_of_a_rectangle(
        rect in small_rect(), transform in invertible_transform()
    ) {
        let area = area_around(rect);
        let moved = transform.transform_rect_in(rect, &area);
        let back = transform.invert().transform_rect_in(moved, &transform.transform_size(area));
        prop_assert_eq!(back, rect);
    }

    #[test]
    fn the_inverse_transform_undoes_a_transform_of_a_point(
        x in 0..5_000i32, y in 0..5_000i32, transform in invertible_transform()
    ) {
        let area = S::new(5_000, 5_000);
        let moved = transform.transform_point_in(P::new(x, y), &area);
        let back = transform.invert().transform_point_in(moved, &transform.transform_size(area));
        prop_assert_eq!(back, P::new(x, y));
    }

    #[test]
    fn a_transform_keeps_the_area_of_a_rectangle_and_stays_inside_the_area(
        rect in small_rect(), transform in any_transform()
    ) {
        let area = area_around(rect);
        let moved = transform.transform_rect_in(rect, &area);
        prop_assert_eq!(moved.size.w * moved.size.h, rect.size.w * rect.size.h);
        if rect.loc.x >= 0 && rect.loc.y >= 0 && transform != Transform::Flipped90 && transform != Transform::Flipped270 {
            prop_assert!(R::from_size(transform.transform_size(area)).contains_rect(moved));
        }
    }

    #[test]
    fn a_buffer_rectangle_goes_back_to_logical_for_any_scale(
        rect in small_rect(), scale in 1..8i32, transform in invertible_transform()
    ) {
        let area = area_around(rect);
        let buffer = rect.to_buffer(scale, transform, &area);
        let buffer_area: Size<i32, Buffer> = area.to_buffer(scale, transform);
        prop_assert_eq!(buffer.to_logical(scale, transform, &buffer_area), rect);
    }

    #[test]
    fn sizes_subtract_to_the_positive_part_and_add_up(a in 0..=i32::MAX, b in 0..=i32::MAX, c in 0..=i32::MAX, d in 0..=i32::MAX) {
        let (x, y) = (S::new(a, b), S::new(c, d));
        let difference = x - y;
        prop_assert_eq!(difference.w, a.saturating_sub(c).max(0));
        prop_assert_eq!(difference.h, b.saturating_sub(d).max(0));
        let sum = x + y;
        prop_assert_eq!(sum.w, a.saturating_add(c));
        prop_assert_eq!(sum.h, b.saturating_add(d));
    }

    #[test]
    fn clamping_a_size_keeps_it_between_the_limits(
        w in small_size(), h in small_size(), min_w in 0..100i32, min_h in 0..100i32,
        extra_w in 0..100i32, extra_h in 0..100i32
    ) {
        let (min, max) = (S::new(min_w, min_h), S::new(min_w + extra_w, min_h + extra_h));
        let clamped = S::new(w, h).clamp(min, max);
        prop_assert!(min.w <= clamped.w && clamped.w <= max.w);
        prop_assert!(min.h <= clamped.h && clamped.h <= max.h);
    }

    #[test]
    fn points_and_sizes_saturate_instead_of_overflowing(
        x in any::<i32>(), y in any::<i32>(), w in 0..=i32::MAX, h in 0..=i32::MAX
    ) {
        let point = P::new(x, y);
        prop_assert_eq!((point + S::new(w, h)).x, x.saturating_add(w));
        prop_assert_eq!((point - S::new(w, h)).y, y.saturating_sub(h));
        prop_assert_eq!((point + point).x, x.saturating_add(x));
        prop_assert_eq!(point - point, P::new(0, 0));
        let _ = point.upscale(i32::MAX).downscale(0);
    }
}
