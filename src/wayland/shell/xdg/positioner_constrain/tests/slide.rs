// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn a_popup_past_the_left_edge_slides_right_until_it_is_inside() {
    assert_eq!(
        geometry((-10, 30), (30, 20), Adjust::SlideX),
        rect((0, 30), (30, 20))
    );
}

#[test]
fn a_popup_past_the_right_edge_slides_left_until_it_is_inside() {
    assert_eq!(
        geometry((90, 30), (30, 20), Adjust::SlideX),
        rect((70, 30), (30, 20))
    );
}

#[test]
fn a_popup_over_the_top_slides_down() {
    assert_eq!(
        geometry((30, -10), (30, 20), Adjust::SlideY),
        rect((30, 0), (30, 20))
    );
}

#[test]
fn a_popup_under_the_bottom_slides_up() {
    assert_eq!(
        geometry((30, 90), (30, 20), Adjust::SlideY),
        rect((30, 80), (30, 20))
    );
}

#[test]
fn a_popup_wider_than_the_target_shows_its_left_edge() {
    // 150 wide at x = 10: 60 past the right edge, 10 from the left one
    assert_eq!(
        geometry((10, 0), (150, 20), Adjust::SlideX),
        rect((0, 0), (150, 20))
    );
}

#[test]
fn a_popup_past_both_edges_slides_to_show_its_left_edge() {
    assert_eq!(
        geometry((-20, 0), (150, 20), Adjust::SlideX),
        rect((0, 0), (150, 20))
    );
}

#[test]
fn a_popup_taller_than_the_target_shows_its_top_edge() {
    assert_eq!(
        geometry((0, 10), (20, 150), Adjust::SlideY),
        rect((0, 0), (20, 150))
    );
}

#[test]
fn a_popup_past_both_edges_in_height_slides_to_show_its_top_edge() {
    assert_eq!(
        geometry((0, -20), (20, 150), Adjust::SlideY),
        rect((0, 0), (20, 150))
    );
}

#[test]
fn sliding_one_axis_leaves_the_other_alone() {
    assert_eq!(
        geometry((-10, -10), (30, 20), Adjust::SlideX),
        rect((0, -10), (30, 20))
    );
    assert_eq!(
        geometry((-10, -10), (30, 20), Adjust::SlideY),
        rect((-10, 0), (30, 20))
    );
}

#[test]
fn both_axes_slide_together_when_both_are_allowed() {
    let both = Adjust::SlideX | Adjust::SlideY;

    assert_eq!(geometry((90, 95), (30, 20), both), rect((70, 80), (30, 20)));
}

#[test]
fn a_popup_that_is_inside_does_not_slide() {
    assert_eq!(
        geometry((10, 10), (30, 20), Adjust::SlideX | Adjust::SlideY),
        rect((10, 10), (30, 20))
    );
}
