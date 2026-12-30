// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use xdg_positioner::{Anchor, Gravity};

use super::*;

/// A positioner whose anchor rectangle is at (10, 20) and measures 31 by 41, so that the middle of an edge
/// is not a whole number and the way it is rounded shows
fn positioner(anchor: Anchor, gravity: Gravity) -> PositionerState {
    PositionerState {
        anchor_rect: Rectangle::new((10, 20).into(), (31, 41).into()),
        anchor_edges: anchor,
        gravity,
        rect_size: (11, 7).into(),
        ..Default::default()
    }
}

#[test]
fn the_anchor_point_is_on_the_edge_or_the_corner_the_anchor_names() {
    let cases = [
        (Anchor::None, (25, 40)),
        (Anchor::Top, (25, 20)),
        (Anchor::Bottom, (25, 61)),
        (Anchor::Left, (10, 40)),
        (Anchor::Right, (41, 40)),
        (Anchor::TopLeft, (10, 20)),
        (Anchor::TopRight, (41, 20)),
        (Anchor::BottomLeft, (10, 61)),
        (Anchor::BottomRight, (41, 61)),
    ];
    for (anchor, point) in cases {
        let state = positioner(anchor, Gravity::None);

        assert_eq!(state.get_anchor_point(), Point::from(point), "{anchor:?}");
    }
}

#[test]
fn an_anchor_has_the_edges_it_names_and_the_corners_that_include_them() {
    let edges = [Anchor::Top, Anchor::Bottom, Anchor::Left, Anchor::Right];
    let cases = [
        (Anchor::None, [false, false, false, false]),
        (Anchor::Top, [true, false, false, false]),
        (Anchor::Bottom, [false, true, false, false]),
        (Anchor::Left, [false, false, true, false]),
        (Anchor::Right, [false, false, false, true]),
        (Anchor::TopLeft, [true, false, true, false]),
        (Anchor::TopRight, [true, false, false, true]),
        (Anchor::BottomLeft, [false, true, true, false]),
        (Anchor::BottomRight, [false, true, false, true]),
    ];
    for (anchor, has) in cases {
        let state = positioner(anchor, Gravity::None);

        let found: Vec<bool> = edges.iter().map(|edge| state.anchor_has_edge(*edge)).collect();

        assert_eq!(found, has, "{anchor:?}");
    }
}

#[test]
fn a_gravity_has_the_edges_it_names_and_the_corners_that_include_them() {
    let edges = [Gravity::Top, Gravity::Bottom, Gravity::Left, Gravity::Right];
    let cases = [
        (Gravity::None, [false, false, false, false]),
        (Gravity::Top, [true, false, false, false]),
        (Gravity::Bottom, [false, true, false, false]),
        (Gravity::Left, [false, false, true, false]),
        (Gravity::Right, [false, false, false, true]),
        (Gravity::TopLeft, [true, false, true, false]),
        (Gravity::TopRight, [true, false, false, true]),
        (Gravity::BottomLeft, [false, true, true, false]),
        (Gravity::BottomRight, [false, true, false, true]),
    ];
    for (gravity, has) in cases {
        let state = positioner(Anchor::None, gravity);

        let found: Vec<bool> = edges.iter().map(|edge| state.gravity_has_edge(*edge)).collect();

        assert_eq!(found, has, "{gravity:?}");
    }
}

#[test]
fn the_popup_grows_away_from_the_anchor_point_the_way_the_gravity_says() {
    // the anchor point is (25, 40); the popup is 11 by 7
    let cases = [
        (Gravity::BottomRight, (25, 40)),
        (Gravity::Right, (25, 37)),
        (Gravity::Bottom, (20, 40)),
        (Gravity::None, (20, 37)),
        (Gravity::Left, (14, 37)),
        (Gravity::Top, (20, 33)),
        (Gravity::TopLeft, (14, 33)),
        (Gravity::TopRight, (25, 33)),
        (Gravity::BottomLeft, (14, 40)),
    ];
    for (gravity, loc) in cases {
        let state = positioner(Anchor::None, gravity);

        let geometry = state.get_geometry();

        assert_eq!(geometry.loc, Point::from(loc), "{gravity:?}");
        assert_eq!(
            geometry.size,
            Size::from((11, 7)),
            "the size is the one the client set"
        );
    }
}

#[test]
fn the_offset_moves_the_popup_from_where_the_anchor_and_gravity_put_it() {
    let state = PositionerState {
        offset: (3, -5).into(),
        ..positioner(Anchor::TopLeft, Gravity::BottomRight)
    };

    assert_eq!(state.get_geometry().loc, Point::from((13, 15)));
}

#[test]
fn a_positioner_is_not_complete_when_any_one_of_its_four_sizes_is_zero() {
    let complete = PositionerState {
        rect_size: (10, 10).into(),
        anchor_rect: Rectangle::new((0, 0).into(), (5, 5).into()),
        ..Default::default()
    };
    assert!(complete.is_complete());

    for broken in [
        PositionerState {
            rect_size: (0, 10).into(),
            ..complete
        },
        PositionerState {
            rect_size: (10, 0).into(),
            ..complete
        },
        PositionerState {
            anchor_rect: Rectangle::new((0, 0).into(), (0, 5).into()),
            ..complete
        },
        PositionerState {
            anchor_rect: Rectangle::new((0, 0).into(), (5, 0).into()),
            ..complete
        },
    ] {
        assert!(!broken.is_complete(), "{broken:?}");
    }
}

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

/// A positioner whose anchor rectangle, popup size and offset are all as far as a client can push them
fn extreme(at: i32, anchor: Anchor, gravity: Gravity) -> PositionerState {
    PositionerState {
        anchor_rect: Rectangle::new((at, at).into(), (i32::MAX, i32::MAX).into()),
        anchor_edges: anchor,
        gravity,
        rect_size: (i32::MAX, i32::MAX).into(),
        offset: (at, at).into(),
        ..Default::default()
    }
}

#[test]
fn extreme_values_saturate_for_every_anchor_and_gravity() {
    for at in [i32::MIN, i32::MAX] {
        for anchor in ANCHORS {
            for gravity in GRAVITIES {
                let geometry = extreme(at, anchor, gravity).get_geometry();

                assert_eq!(
                    geometry.size,
                    Size::from((i32::MAX, i32::MAX)),
                    "{at} {anchor:?} {gravity:?}"
                );
            }
        }
    }
}

#[test]
fn a_popup_pushed_past_the_bounds_stops_at_them() {
    let far = extreme(i32::MAX, Anchor::BottomRight, Gravity::BottomRight);
    assert_eq!(far.get_anchor_point(), Point::from((i32::MAX, i32::MAX)));
    assert_eq!(far.get_geometry().loc, Point::from((i32::MAX, i32::MAX)));

    let near = extreme(i32::MIN, Anchor::TopLeft, Gravity::TopLeft);
    assert_eq!(near.get_anchor_point(), Point::from((i32::MIN, i32::MIN)));
    assert_eq!(near.get_geometry().loc, Point::from((i32::MIN, i32::MIN)));
}
