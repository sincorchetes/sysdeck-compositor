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
