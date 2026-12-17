// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn a_flip_that_fixes_the_overflow_leaves_nothing_to_slide() {
    let state = PositionerState {
        anchor_rect: rect((80, 40), (10, 10)),
        anchor_edges: Anchor::Right,
        gravity: Gravity::Right,
        rect_size: (30, 20).into(),
        constraint_adjustment: Adjust::FlipX | Adjust::SlideX,
        ..Default::default()
    };

    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((50, 35), (30, 20))
    );
}

#[test]
fn a_flip_that_does_not_fit_is_followed_by_a_slide_from_the_original_place() {
    let narrow = rect((0, 0), (40, 100));
    let state = PositionerState {
        anchor_rect: rect((20, 40), (10, 10)),
        anchor_edges: Anchor::Right,
        gravity: Gravity::Right,
        rect_size: (30, 20).into(),
        constraint_adjustment: Adjust::FlipX | Adjust::SlideX,
        ..Default::default()
    };

    // not flipped, it is at 30 to 60: it slides 20 to the left
    assert_eq!(state.get_unconstrained_geometry(narrow), rect((10, 35), (30, 20)));
}

#[test]
fn a_slide_that_cannot_fit_the_popup_is_followed_by_a_resize() {
    // 150 wide in a target of 100: the slide shows the left edge, the resize cuts the rest
    let both = Adjust::SlideX | Adjust::ResizeX;

    assert_eq!(geometry((20, 0), (150, 20), both), rect((0, 0), (100, 20)));
}

#[test]
fn a_resize_that_is_not_allowed_leaves_the_part_a_slide_could_not_fit() {
    assert_eq!(
        geometry((20, 0), (150, 20), Adjust::SlideY),
        rect((20, 0), (150, 20))
    );
}

#[test]
fn a_slide_that_fits_leaves_nothing_to_resize() {
    let both = Adjust::SlideX | Adjust::ResizeX;

    assert_eq!(geometry((-10, 0), (30, 20), both), rect((0, 0), (30, 20)));
}

#[test]
fn the_vertical_axis_slides_then_resizes_the_same_way() {
    let both = Adjust::SlideY | Adjust::ResizeY;

    assert_eq!(geometry((0, 20), (20, 150), both), rect((0, 0), (20, 100)));
}

#[test]
fn all_the_adjustments_together_keep_a_popup_that_fits_where_a_flip_puts_it() {
    let state = PositionerState {
        anchor_rect: rect((80, 80), (10, 10)),
        anchor_edges: Anchor::BottomRight,
        gravity: Gravity::BottomRight,
        rect_size: (30, 30).into(),
        constraint_adjustment: Adjust::all(),
        ..Default::default()
    };

    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((50, 50), (30, 30))
    );
}
