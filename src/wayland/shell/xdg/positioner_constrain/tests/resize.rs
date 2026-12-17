// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn a_popup_past_the_left_edge_loses_the_part_that_is_out() {
    assert_eq!(
        geometry((-10, 30), (30, 20), Adjust::ResizeX),
        rect((0, 30), (20, 20))
    );
}

#[test]
fn a_popup_past_the_right_edge_loses_the_part_that_is_out() {
    assert_eq!(
        geometry((90, 30), (30, 20), Adjust::ResizeX),
        rect((90, 30), (10, 20))
    );
}

#[test]
fn a_popup_past_both_edges_loses_both_parts() {
    assert_eq!(
        geometry((-10, 0), (130, 20), Adjust::ResizeX),
        rect((0, 0), (100, 20))
    );
}

#[test]
fn a_popup_over_the_top_loses_the_part_that_is_out() {
    assert_eq!(
        geometry((30, -10), (30, 20), Adjust::ResizeY),
        rect((30, 0), (30, 10))
    );
}

#[test]
fn a_popup_under_the_bottom_loses_the_part_that_is_out() {
    assert_eq!(
        geometry((30, 90), (30, 20), Adjust::ResizeY),
        rect((30, 90), (30, 10))
    );
}

#[test]
fn a_popup_past_both_edges_in_height_loses_both_parts() {
    assert_eq!(
        geometry((0, -10), (20, 130), Adjust::ResizeY),
        rect((0, 0), (20, 100))
    );
}

#[test]
fn a_popup_wholly_out_is_not_resized_to_nothing() {
    // 40 out of the left edge, and the popup is 30 wide: a clamp would leave nothing
    assert_eq!(
        geometry((-40, 0), (30, 20), Adjust::ResizeX),
        rect((-40, 0), (30, 20))
    );
    assert_eq!(
        geometry((0, -40), (20, 30), Adjust::ResizeY),
        rect((0, -40), (20, 30))
    );
}

#[test]
fn a_popup_as_far_out_as_it_is_wide_is_not_resized_either() {
    assert_eq!(
        geometry((-30, 0), (30, 20), Adjust::ResizeX),
        rect((-30, 0), (30, 20))
    );
    assert_eq!(
        geometry((130, 0), (30, 20), Adjust::ResizeX),
        rect((130, 0), (30, 20))
    );
    assert_eq!(
        geometry((0, -30), (20, 30), Adjust::ResizeY),
        rect((0, -30), (20, 30))
    );
    assert_eq!(
        geometry((0, 130), (20, 30), Adjust::ResizeY),
        rect((0, 130), (20, 30))
    );
}

#[test]
fn a_popup_one_pixel_short_of_wholly_out_keeps_that_pixel() {
    assert_eq!(
        geometry((-29, 0), (30, 20), Adjust::ResizeX),
        rect((0, 0), (1, 20))
    );
    assert_eq!(
        geometry((0, -29), (20, 30), Adjust::ResizeY),
        rect((0, 0), (20, 1))
    );
    assert_eq!(
        geometry((99, 0), (30, 20), Adjust::ResizeX),
        rect((99, 0), (1, 20))
    );
}

#[test]
fn nothing_is_resized_unless_it_is_allowed() {
    assert_eq!(
        geometry((-10, -10), (30, 20), Adjust::SlideX),
        rect((0, -10), (30, 20))
    );
}

#[test]
fn a_popup_that_starts_where_the_target_ends_is_not_resized_to_nothing() {
    assert_eq!(
        geometry((100, 0), (30, 20), Adjust::ResizeX),
        rect((100, 0), (30, 20))
    );
    assert_eq!(
        geometry((0, 100), (20, 30), Adjust::ResizeY),
        rect((0, 100), (20, 30))
    );
}
