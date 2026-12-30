// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn the_offsets_say_how_far_each_edge_of_the_popup_is_out_of_the_target() {
    // 10 to the left, 20 to the right, 5 over the top, 30 under the bottom
    let popup = rect((-10, -5), (130, 135));

    assert_eq!(compute_offsets(target(), popup), (10, 20, 5, 30));
}

#[test]
fn a_popup_inside_has_negative_offsets() {
    let popup = rect((10, 20), (30, 40));

    assert_eq!(compute_offsets(target(), popup), (-10, -60, -20, -40));
}

#[test]
fn the_target_does_not_have_to_be_at_the_origin() {
    let target = rect((50, 60), (100, 100));
    let popup = rect((40, 70), (30, 20));

    assert_eq!(compute_offsets(target, popup), (10, -80, -10, -70));
}

#[test]
fn the_offsets_of_rectangles_at_the_ends_of_the_range_do_not_overflow() {
    let target = rect((i32::MIN, i32::MIN), (1, 1));
    let popup = rect((i32::MAX - 1, i32::MAX - 1), (1, 1));
    // the popup's left edge is at MAX - 1 and the target's at MIN; the popup's right edge is at MAX and
    // the target's at MIN + 1
    let left = i64::from(i32::MIN) - (i64::from(i32::MAX) - 1);
    let right = i64::from(i32::MAX) - (i64::from(i32::MIN) + 1);

    assert_eq!(compute_offsets(target, popup), (left, right, left, right));
}

#[test]
fn a_shift_saturates_at_the_bounds_of_i32() {
    assert_eq!(shift(5, -3), 2);
    assert_eq!(shift(i32::MAX, 1), i32::MAX);
    assert_eq!(shift(i32::MIN, -1), i32::MIN);
    assert_eq!(shift(0, i64::MAX), i32::MAX);
    assert_eq!(shift(0, i64::MIN), i32::MIN);
}
