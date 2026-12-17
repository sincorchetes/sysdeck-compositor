// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the arithmetic of points, sizes, scales and rectangles

use super::{Logical, Point, Rectangle, Scale, Size};

type P = Point<i32, Logical>;
type S = Size<i32, Logical>;
type R = Rectangle<i32, Logical>;

#[test]
fn points_add_and_subtract_per_axis_and_saturate() {
    assert_eq!(P::new(1, 2) + P::new(10, 20), P::new(11, 22));
    assert_eq!(P::new(1, 2) - P::new(10, 20), P::new(-9, -18));
    assert_eq!(
        P::new(i32::MAX, i32::MIN) + P::new(1, -1),
        P::new(i32::MAX, i32::MIN)
    );
    assert_eq!(
        P::new(i32::MIN, i32::MAX) - P::new(1, -1),
        P::new(i32::MIN, i32::MAX)
    );

    let mut point = P::new(5, 5);
    point += P::new(1, 2);
    assert_eq!(point, P::new(6, 7));
    point -= P::new(10, 10);
    assert_eq!(point, P::new(-4, -3));
}

#[test]
fn a_point_moves_by_a_size() {
    assert_eq!(P::new(1, 2) + S::new(10, 20), P::new(11, 22));
    assert_eq!(P::new(1, 2) - S::new(10, 20), P::new(-9, -18));
    assert_eq!(P::new(i32::MAX, 0) + S::new(1, 1), P::new(i32::MAX, 1));
    assert_eq!(P::new(i32::MIN, 0) - S::new(1, 1), P::new(i32::MIN, -1));
}

#[test]
fn a_point_becomes_a_size_by_value_or_by_absolute_value() {
    assert_eq!(P::new(3, 4).to_size(), S::new(3, 4));
    assert_eq!(P::new(-3, 4).to_size_abs(), S::new(3, 4));
    assert_eq!(S::new(3, 4).to_point(), P::new(3, 4));
    assert_eq!(<(i32, i32)>::from(P::new(3, 4)), (3, 4));
    assert_eq!(<(i32, i32)>::from(S::new(3, 4)), (3, 4));
}

#[test]
fn scaling_a_point_multiplies_or_divides_each_axis() {
    assert_eq!(P::new(3, -4).upscale((2, 3)), P::new(6, -12));
    assert_eq!(P::new(7, -9).downscale((2, 3)), P::new(3, -3));
    assert_eq!(P::new(3, -4).upscale(2), P::new(6, -8));
    assert_eq!(P::new(i32::MAX, 1).upscale(2), P::new(i32::MAX, 2));
    assert_eq!(P::new(5, 6).downscale(0), P::new(i32::MAX, i32::MAX));
}

#[test]
fn a_point_is_constrained_to_the_rectangle() {
    let rect = R::new((10, 20).into(), (30, 40).into());
    assert_eq!(P::new(0, 0).constrain(rect), P::new(10, 20));
    assert_eq!(P::new(100, 100).constrain(rect), P::new(40, 60));
    assert_eq!(P::new(15, 25).constrain(rect), P::new(15, 25));
    assert_eq!(P::new(15, 100).constrain(rect), P::new(15, 60));
}

#[test]
fn constraining_to_a_rectangle_at_the_edge_of_the_range_does_not_overflow() {
    let rect = R::new((i32::MAX, 0).into(), (1, 1).into());
    assert_eq!(P::new(0, 0).constrain(rect), P::new(i32::MAX, 0));
}

#[test]
fn float_points_convert_to_integers_by_rounding_rules() {
    let point = Point::<f64, Logical>::new(1.5, -1.5);
    assert_eq!(point.to_i32_round::<i32>(), P::new(2, -2));
    assert_eq!(point.to_i32_floor::<i32>(), P::new(1, -2));
    assert_eq!(point.to_i32_ceil::<i32>(), P::new(2, -1));
    assert_eq!(P::new(3, -4).to_f64(), Point::<f64, Logical>::new(3.0, -4.0));
}

#[test]
fn float_sizes_convert_to_integers_by_rounding_rules() {
    let size = Size::<f64, Logical>::new(1.5, 2.25);
    assert_eq!(size.to_i32_round::<i32>(), S::new(2, 2));
    assert_eq!(size.to_i32_floor::<i32>(), S::new(1, 2));
    assert_eq!(size.to_i32_ceil::<i32>(), S::new(2, 3));
    assert_eq!(S::new(3, 4).to_f64(), Size::<f64, Logical>::new(3.0, 4.0));
}

#[test]
fn sizes_add_per_axis_and_saturate() {
    assert_eq!(S::new(1, 2) + S::new(10, 20), S::new(11, 22));
    assert_eq!(S::new(i32::MAX, 1) + S::new(1, 1), S::new(i32::MAX, 2));

    let mut size = S::new(1, 2);
    size += S::new(10, 20);
    assert_eq!(size, S::new(11, 22));
}

#[test]
fn subtracting_sizes_never_goes_below_zero_per_axis() {
    assert_eq!(S::new(10, 3) - S::new(4, 5), S::new(6, 0));
    let mut size = S::new(10, 3);
    size -= S::new(4, 5);
    assert_eq!(size, S::new(6, 0));
    size -= S::new(100, 100);
    assert_eq!(size, S::new(0, 0));
}

#[test]
fn sizes_scale_by_a_number_and_divide_into_a_scale() {
    assert_eq!(S::new(10, 20) * 3, S::new(30, 60));
    assert_eq!(S::new(10, 20) / 5, S::new(2, 4));
    let scale: Scale<i32> = S::new(30, 40) / Size::<i32, Logical>::new(10, 20);
    assert_eq!(scale, Scale { x: 3, y: 2 });
}

#[test]
fn sizes_scale_per_axis() {
    assert_eq!(S::new(3, 4).upscale((2, 5)), S::new(6, 20));
    assert_eq!(S::new(9, 20).downscale((2, 5)), S::new(4, 4));
    assert_eq!(S::new(i32::MAX, 4).upscale(2), S::new(i32::MAX, 8));
}

#[test]
fn sizes_are_clamped_between_a_minimum_and_a_maximum() {
    let min = S::new(10, 10);
    let max = S::new(100, 50);
    assert_eq!(S::new(5, 5).clamp(min, max), S::new(10, 10));
    assert_eq!(S::new(500, 500).clamp(min, max), S::new(100, 50));
    assert_eq!(S::new(50, 20).clamp(min, max), S::new(50, 20));
}

#[test]
fn a_size_is_empty_when_either_side_is_zero() {
    assert!(S::new(0, 5).is_empty());
    assert!(S::new(5, 0).is_empty());
    assert!(S::new(0, 0).is_empty());
    assert!(!S::new(1, 1).is_empty());
    assert!(R::new((5, 5).into(), (0, 3).into()).is_empty());
    assert!(!R::new((0, 0).into(), (1, 1).into()).is_empty());
}

#[test]
fn scales_convert_from_numbers_and_multiply_per_axis() {
    assert_eq!(Scale::from(2), Scale { x: 2, y: 2 });
    assert_eq!(Scale::from((2, 3)), Scale { x: 2, y: 3 });
    assert_eq!(Scale::from((2, 3)) * (4, 5), Scale { x: 8, y: 15 });
    assert_eq!(Scale::from((2, 3)) * 4, Scale { x: 8, y: 12 });
    assert_eq!(Scale::from((2, 3)).to_f64(), Scale { x: 2.0, y: 3.0 });
}

#[test]
fn rectangles_are_built_from_their_parts() {
    let rect = R::new((1, 2).into(), (3, 4).into());
    assert_eq!(rect.loc, P::new(1, 2));
    assert_eq!(rect.size, S::new(3, 4));
    assert_eq!(R::from_size((3, 4).into()), R::new((0, 0).into(), (3, 4).into()));
    assert_eq!(R::zero(), R::default());
    assert_eq!(R::zero(), R::new((0, 0).into(), (0, 0).into()));
    assert_eq!(
        R::from_extremities((1, 2), (4, 6)),
        R::new((1, 2).into(), (3, 4).into())
    );
}

#[test]
fn a_rectangle_contains_the_points_up_to_but_not_including_its_far_edge() {
    let rect = R::new((10, 20).into(), (30, 40).into());
    assert!(rect.contains((10, 20)));
    assert!(rect.contains((39, 59)));
    assert!(!rect.contains((40, 59)));
    assert!(!rect.contains((39, 60)));
    assert!(!rect.contains((9, 20)));
    assert!(!rect.contains((10, 19)));
    assert!(!R::zero().contains((0, 0)));
}

#[test]
fn rectangles_that_only_touch_do_not_overlap_but_do_touch() {
    let rect = R::new((0, 0).into(), (10, 10).into());
    let right = R::new((10, 0).into(), (10, 10).into());
    let below = R::new((0, 10).into(), (10, 10).into());
    let apart = R::new((11, 0).into(), (10, 10).into());
    assert!(!rect.overlaps(right) && rect.overlaps_or_touches(right));
    assert!(!rect.overlaps(below) && rect.overlaps_or_touches(below));
    assert!(!rect.overlaps(apart) && !rect.overlaps_or_touches(apart));
    assert!(rect.overlaps(R::new((9, 9).into(), (10, 10).into())));
}

#[test]
fn the_intersection_is_the_shared_area_or_nothing() {
    let a = R::new((0, 0).into(), (10, 10).into());
    let b = R::new((5, 3).into(), (10, 10).into());
    assert_eq!(a.intersection(b), Some(R::new((5, 3).into(), (5, 7).into())));
    assert_eq!(a.intersection(R::new((10, 0).into(), (5, 5).into())), None);
    assert_eq!(a.intersection(a), Some(a));
}

#[test]
fn the_bounding_box_covers_every_point() {
    let points = [P::new(3, 9), P::new(-2, 4), P::new(7, -1)];
    assert_eq!(R::bounding_box(points), R::new((-2, -1).into(), (9, 10).into()));
    assert_eq!(R::bounding_box([]), R::default());
    assert_eq!(
        R::bounding_box([P::new(4, 5)]),
        R::new((4, 5).into(), (0, 0).into())
    );
}

#[test]
fn merging_gives_the_smallest_rectangle_holding_both() {
    let a = R::new((0, 0).into(), (10, 10).into());
    let b = R::new((20, 5).into(), (5, 30).into());
    assert_eq!(a.merge(b), R::new((0, 0).into(), (25, 35).into()));
    assert_eq!(b.merge(a), a.merge(b));
}

#[test]
fn subtracting_rectangles_that_do_not_overlap_keeps_the_original() {
    let rect = R::new((0, 0).into(), (10, 10).into());
    let far = R::new((50, 50).into(), (10, 10).into());
    assert_eq!(rect.subtract_rect(far), vec![rect]);
    assert_eq!(rect.subtract_rects([far, far]), vec![rect]);
    assert!(R::subtract_rects_many([], [rect]).is_empty());
    assert_eq!(R::subtract_rects_many([rect], []), vec![rect]);
}

#[test]
fn subtracting_several_rectangles_removes_each_of_them() {
    let rect = R::new((0, 0).into(), (10, 10).into());
    let left_half = R::new((0, 0).into(), (5, 10).into());
    let top_right = R::new((5, 0).into(), (5, 5).into());
    assert_eq!(
        rect.subtract_rects([left_half, top_right]),
        vec![R::new((5, 5).into(), (5, 5).into())]
    );
    assert!(rect.subtract_rects([rect]).is_empty());
}

#[test]
fn rectangles_scale_by_location_and_size() {
    let rect = R::new((1, 2).into(), (3, 4).into());
    assert_eq!(rect.upscale((2, 3)), R::new((2, 6).into(), (6, 12).into()));
    assert_eq!(rect.upscale(2).downscale(2), rect);
    assert_eq!(rect.to_f64().loc, Point::<f64, Logical>::new(1.0, 2.0));
    assert_eq!(rect.to_f64().size, Size::<f64, Logical>::new(3.0, 4.0));
}

#[test]
fn subtracting_from_a_rectangle_with_no_area_that_does_not_overlap_gives_it_back_whole() {
    let other = R::new((0, 0).into(), (10, 10).into());

    // no overlap, so the original is returned, as the documentation says, empty or not
    let outside = R::new((50, 50).into(), (0, 0).into());
    assert_eq!(outside.subtract_rect(other), vec![outside]);
    let on_the_edge = R::new((10, 3).into(), (0, 0).into());
    assert_eq!(on_the_edge.subtract_rect(other), vec![on_the_edge]);
    let same = R::new((0, 0).into(), (0, 0).into());
    assert_eq!(same.subtract_rect(same), vec![same]);
}

#[test]
fn subtracting_a_rectangle_with_no_area_that_lies_inside_the_other_leaves_nothing() {
    let other = R::new((0, 0).into(), (10, 10).into());
    let inside = R::new((5, 5).into(), (0, 0).into());

    assert_eq!(inside.subtract_rect(other), vec![]);
}

#[test]
fn a_rectangle_with_no_width_inside_another_overlaps_it_with_an_empty_intersection() {
    let outer = R::new((0, 0).into(), (10, 10).into());
    let line = R::new((5, 0).into(), (0, 10).into());

    // how the comparison of the edges behaves today, written down so a change of it is noticed
    assert!(outer.overlaps(line));
    let shared = outer.intersection(line).unwrap();
    assert!(shared.is_empty());
    assert_eq!(shared, line);
}

#[test]
fn debug_output_names_the_space_and_the_fields() {
    let point = format!("{:?}", P::new(1, 2));
    assert!(point.contains("Logical") && point.contains("x: 1") && point.contains("y: 2"));
    let size = format!("{:?}", S::new(3, 4));
    assert!(size.contains("Logical") && size.contains("w: 3") && size.contains("h: 4"));
    let rect = format!("{:?}", R::new((1, 2).into(), (3, 4).into()));
    assert!(rect.contains("Rectangle") && rect.contains("width: 3") && rect.contains("height: 4"));
}
