// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn the_horizontal_inversion_swaps_left_and_right_and_leaves_the_rest() {
    let cases = [
        (Anchor::None, Anchor::None),
        (Anchor::Top, Anchor::Top),
        (Anchor::Bottom, Anchor::Bottom),
        (Anchor::Left, Anchor::Right),
        (Anchor::Right, Anchor::Left),
        (Anchor::TopLeft, Anchor::TopRight),
        (Anchor::TopRight, Anchor::TopLeft),
        (Anchor::BottomLeft, Anchor::BottomRight),
        (Anchor::BottomRight, Anchor::BottomLeft),
    ];
    for (anchor, inverted) in cases {
        assert_eq!(invert_anchor_x(anchor), inverted, "{anchor:?}");
    }
}

#[test]
fn the_vertical_inversion_swaps_top_and_bottom_and_leaves_the_rest() {
    let cases = [
        (Anchor::None, Anchor::None),
        (Anchor::Left, Anchor::Left),
        (Anchor::Right, Anchor::Right),
        (Anchor::Top, Anchor::Bottom),
        (Anchor::Bottom, Anchor::Top),
        (Anchor::TopLeft, Anchor::BottomLeft),
        (Anchor::TopRight, Anchor::BottomRight),
        (Anchor::BottomLeft, Anchor::TopLeft),
        (Anchor::BottomRight, Anchor::TopRight),
    ];
    for (anchor, inverted) in cases {
        assert_eq!(invert_anchor_y(anchor), inverted, "{anchor:?}");
    }
}

#[test]
fn the_gravity_is_inverted_horizontally_the_same_way() {
    let cases = [
        (Gravity::None, Gravity::None),
        (Gravity::Top, Gravity::Top),
        (Gravity::Bottom, Gravity::Bottom),
        (Gravity::Left, Gravity::Right),
        (Gravity::Right, Gravity::Left),
        (Gravity::TopLeft, Gravity::TopRight),
        (Gravity::TopRight, Gravity::TopLeft),
        (Gravity::BottomLeft, Gravity::BottomRight),
        (Gravity::BottomRight, Gravity::BottomLeft),
    ];
    for (gravity, inverted) in cases {
        assert_eq!(invert_gravity_x(gravity), inverted, "{gravity:?}");
    }
}

#[test]
fn the_gravity_is_inverted_vertically_the_same_way() {
    let cases = [
        (Gravity::None, Gravity::None),
        (Gravity::Left, Gravity::Left),
        (Gravity::Right, Gravity::Right),
        (Gravity::Top, Gravity::Bottom),
        (Gravity::Bottom, Gravity::Top),
        (Gravity::TopLeft, Gravity::BottomLeft),
        (Gravity::TopRight, Gravity::BottomRight),
        (Gravity::BottomLeft, Gravity::TopLeft),
        (Gravity::BottomRight, Gravity::TopRight),
    ];
    for (gravity, inverted) in cases {
        assert_eq!(invert_gravity_y(gravity), inverted, "{gravity:?}");
    }
}
