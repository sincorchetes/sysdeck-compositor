// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

/// A popup to the right of an anchor rectangle at (80, 40), 10 by 10, and 30 by 20 itself: it ends at 120
fn to_the_right(adjust: Adjust) -> PositionerState {
    PositionerState {
        anchor_rect: rect((80, 40), (10, 10)),
        anchor_edges: Anchor::Right,
        gravity: Gravity::Right,
        rect_size: (30, 20).into(),
        constraint_adjustment: adjust,
        ..Default::default()
    }
}

/// A popup under an anchor rectangle at (40, 80), 10 by 10, and 20 by 30 itself: it ends at 120
fn under(adjust: Adjust) -> PositionerState {
    PositionerState {
        anchor_rect: rect((40, 80), (10, 10)),
        anchor_edges: Anchor::Bottom,
        gravity: Gravity::Bottom,
        rect_size: (20, 30).into(),
        constraint_adjustment: adjust,
        ..Default::default()
    }
}

#[test]
fn a_popup_past_the_right_edge_goes_to_the_left_of_the_anchor() {
    let state = to_the_right(Adjust::FlipX);

    assert_eq!(state.get_geometry().loc, Point::from((90, 35)));
    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((50, 35), (30, 20))
    );
}

#[test]
fn a_popup_under_the_bottom_goes_over_the_anchor() {
    let state = under(Adjust::FlipY);

    assert_eq!(state.get_geometry().loc, Point::from((35, 90)));
    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((35, 50), (20, 30))
    );
}

#[test]
fn a_flip_that_does_not_fit_either_is_undone() {
    // the target is 40 wide: on the right the popup ends at 60, on the left it starts at -10
    let narrow = rect((0, 0), (40, 100));
    let state = PositionerState {
        anchor_rect: rect((20, 40), (10, 10)),
        ..to_the_right(Adjust::FlipX)
    };

    assert_eq!(state.get_unconstrained_geometry(narrow), state.get_geometry());
}

#[test]
fn a_flip_that_fits_exactly_is_applied() {
    // flipped, the popup is at 50 to 80, and the target ends at 80
    let target = rect((0, 0), (80, 100));

    let flipped = to_the_right(Adjust::FlipX).get_unconstrained_geometry(target);

    assert_eq!(flipped, rect((50, 35), (30, 20)));
}

#[test]
fn a_flip_that_overflows_by_a_pixel_is_not_applied() {
    // flipped, the popup is at 50 to 80, and the target ends at 79
    let target = rect((0, 0), (79, 100));
    let state = to_the_right(Adjust::FlipX);

    assert_eq!(state.get_unconstrained_geometry(target), state.get_geometry());
}

#[test]
fn a_popup_inside_is_not_flipped() {
    let state = PositionerState {
        anchor_rect: rect((10, 40), (10, 10)),
        ..to_the_right(Adjust::FlipX | Adjust::FlipY)
    };

    assert_eq!(state.get_unconstrained_geometry(target()), state.get_geometry());
}

#[test]
fn the_flip_is_not_made_unless_it_is_allowed() {
    let state = to_the_right(Adjust::SlideY);

    assert_eq!(state.get_unconstrained_geometry(target()), state.get_geometry());
}

#[test]
fn a_flip_on_one_axis_leaves_the_other_alone() {
    let state = PositionerState {
        anchor_rect: rect((80, 80), (10, 10)),
        anchor_edges: Anchor::BottomRight,
        gravity: Gravity::BottomRight,
        rect_size: (30, 30).into(),
        constraint_adjustment: Adjust::FlipX,
        ..Default::default()
    };

    let flipped = state.get_unconstrained_geometry(target());

    // x went to the left of the anchor; y stays under it and keeps overflowing
    assert_eq!(flipped, rect((50, 90), (30, 30)));
}

#[test]
fn both_axes_flip_when_both_are_allowed_and_both_overflow() {
    let state = PositionerState {
        anchor_rect: rect((80, 80), (10, 10)),
        anchor_edges: Anchor::BottomRight,
        gravity: Gravity::BottomRight,
        rect_size: (30, 30).into(),
        constraint_adjustment: Adjust::FlipX | Adjust::FlipY,
        ..Default::default()
    };

    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((50, 50), (30, 30))
    );
}

#[test]
fn flipping_the_horizontal_axis_does_not_make_the_vertical_one_look_fixed() {
    // overflows at the bottom only, and only the horizontal flip is allowed: nothing changes
    let state = PositionerState {
        anchor_rect: rect((10, 80), (10, 10)),
        anchor_edges: Anchor::BottomRight,
        gravity: Gravity::BottomRight,
        rect_size: (30, 30).into(),
        constraint_adjustment: Adjust::FlipX,
        ..Default::default()
    };

    assert_eq!(state.get_unconstrained_geometry(target()), state.get_geometry());
}

#[test]
fn a_popup_past_the_left_edge_goes_to_the_right_of_the_anchor() {
    let state = PositionerState {
        anchor_rect: rect((20, 40), (10, 10)),
        anchor_edges: Anchor::Left,
        gravity: Gravity::Left,
        rect_size: (30, 20).into(),
        constraint_adjustment: Adjust::FlipX,
        ..Default::default()
    };

    assert_eq!(state.get_geometry().loc, Point::from((-10, 35)));
    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((30, 35), (30, 20))
    );
}

#[test]
fn a_popup_over_the_top_goes_under_the_anchor() {
    let state = PositionerState {
        anchor_rect: rect((40, 20), (10, 10)),
        anchor_edges: Anchor::Top,
        gravity: Gravity::Top,
        rect_size: (20, 30).into(),
        constraint_adjustment: Adjust::FlipY,
        ..Default::default()
    };

    assert_eq!(state.get_geometry().loc, Point::from((35, -10)));
    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((35, 30), (20, 30))
    );
}

/// A popup that touches an edge is not out of the target, even if the other side would fit as well
#[test]
fn a_popup_touching_the_left_edge_is_not_flipped() {
    let state = PositionerState {
        anchor_rect: rect((30, 40), (10, 10)),
        anchor_edges: Anchor::Left,
        gravity: Gravity::Left,
        rect_size: (30, 20).into(),
        constraint_adjustment: Adjust::FlipX,
        ..Default::default()
    };

    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((0, 35), (30, 20))
    );
}

#[test]
fn a_popup_touching_the_right_edge_is_not_flipped() {
    let state = PositionerState {
        anchor_rect: rect((60, 40), (10, 10)),
        anchor_edges: Anchor::Right,
        gravity: Gravity::Right,
        rect_size: (30, 20).into(),
        constraint_adjustment: Adjust::FlipX,
        ..Default::default()
    };

    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((70, 35), (30, 20))
    );
}

#[test]
fn a_popup_touching_the_top_edge_is_not_flipped() {
    let state = PositionerState {
        anchor_rect: rect((40, 30), (10, 10)),
        anchor_edges: Anchor::Top,
        gravity: Gravity::Top,
        rect_size: (20, 30).into(),
        constraint_adjustment: Adjust::FlipY,
        ..Default::default()
    };

    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((35, 0), (20, 30))
    );
}

#[test]
fn a_popup_touching_the_bottom_edge_is_not_flipped() {
    let state = PositionerState {
        anchor_rect: rect((40, 60), (10, 10)),
        anchor_edges: Anchor::Bottom,
        gravity: Gravity::Bottom,
        rect_size: (20, 30).into(),
        constraint_adjustment: Adjust::FlipY,
        ..Default::default()
    };

    assert_eq!(
        state.get_unconstrained_geometry(target()),
        rect((35, 70), (20, 30))
    );
}

#[test]
fn a_vertical_flip_that_does_not_fit_either_is_undone() {
    // the target is 40 high: under the anchor the popup ends at 60, over it it starts at -10
    let short = rect((0, 0), (100, 40));
    let state = PositionerState {
        anchor_rect: rect((40, 20), (10, 10)),
        anchor_edges: Anchor::Bottom,
        gravity: Gravity::Bottom,
        rect_size: (20, 30).into(),
        constraint_adjustment: Adjust::FlipY,
        ..Default::default()
    };

    assert_eq!(state.get_unconstrained_geometry(short), state.get_geometry());
}
