// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

const ANCHORS: [Anchor; 9] = [
    Anchor::None,
    Anchor::Top,
    Anchor::Bottom,
    Anchor::Left,
    Anchor::Right,
    Anchor::TopLeft,
    Anchor::TopRight,
    Anchor::BottomLeft,
    Anchor::BottomRight,
];

const GRAVITIES: [Gravity; 9] = [
    Gravity::None,
    Gravity::Top,
    Gravity::Bottom,
    Gravity::Left,
    Gravity::Right,
    Gravity::TopLeft,
    Gravity::TopRight,
    Gravity::BottomLeft,
    Gravity::BottomRight,
];

/// Every adjustment a client can ask for at once
fn every_adjustment() -> Adjust {
    Adjust::FlipX | Adjust::FlipY | Adjust::SlideX | Adjust::SlideY | Adjust::ResizeX | Adjust::ResizeY
}

#[test]
fn extreme_positioners_are_constrained_without_overflowing() {
    let targets = [
        target(),
        rect((i32::MIN, i32::MIN), (i32::MAX, i32::MAX)),
        rect((i32::MAX - 100, i32::MAX - 100), (100, 100)),
    ];
    for at in [i32::MIN, i32::MAX] {
        for anchor in ANCHORS {
            for gravity in GRAVITIES {
                let state = PositionerState {
                    anchor_rect: rect((at, at), (i32::MAX, i32::MAX)),
                    anchor_edges: anchor,
                    gravity,
                    rect_size: (i32::MAX, i32::MAX).into(),
                    offset: (at, at).into(),
                    constraint_adjustment: every_adjustment(),
                    ..Default::default()
                };
                for target in targets {
                    let geometry = state.get_unconstrained_geometry(target);

                    assert!(
                        geometry.size.w > 0 && geometry.size.h > 0,
                        "{at} {anchor:?} {gravity:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_popup_at_the_far_edge_slides_back_into_the_target() {
    let popup = popup_at((i32::MAX, i32::MAX), (10, 10), Adjust::SlideX | Adjust::SlideY);

    assert_eq!(
        popup.get_unconstrained_geometry(target()),
        rect((90, 90), (10, 10))
    );
}

#[test]
fn a_popup_at_the_near_edge_slides_back_into_the_target() {
    let popup = popup_at((i32::MIN, i32::MIN), (10, 10), Adjust::SlideX | Adjust::SlideY);

    assert_eq!(popup.get_unconstrained_geometry(target()), rect((0, 0), (10, 10)));
}

#[test]
fn a_huge_popup_far_away_slides_to_the_far_edge_of_a_target_far_away() {
    let target = rect((i32::MIN, i32::MIN), (100, 100));
    let popup = popup_at((i32::MAX - 10, 0), (10, 10), Adjust::SlideX);

    assert_eq!(popup.get_unconstrained_geometry(target).loc.x, i32::MIN + 90);
}
