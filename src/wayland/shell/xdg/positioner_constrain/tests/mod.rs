// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use xdg_positioner::{Anchor, ConstraintAdjustment as Adjust, Gravity};

use super::*;

/// The area the popup has to stay in: 100 by 100, at the origin
fn target() -> Rectangle<i32, Logical> {
    Rectangle::new((0, 0).into(), (100, 100).into())
}

/// A positioner that puts a popup of the given size at `at`: the anchor rectangle has no area at the
/// origin and the popup grows to the bottom right of it, so the offset is the position
fn popup_at(at: (i32, i32), size: (i32, i32), adjust: Adjust) -> PositionerState {
    PositionerState {
        rect_size: size.into(),
        offset: at.into(),
        gravity: Gravity::BottomRight,
        constraint_adjustment: adjust,
        ..Default::default()
    }
}

fn geometry(at: (i32, i32), size: (i32, i32), adjust: Adjust) -> Rectangle<i32, Logical> {
    popup_at(at, size, adjust).get_unconstrained_geometry(target())
}

fn rect(at: (i32, i32), size: (i32, i32)) -> Rectangle<i32, Logical> {
    Rectangle::new(at.into(), size.into())
}

mod extremes;
mod flip;
mod inversions;
mod nothing_to_do;
mod offsets;
mod order;
mod resize;
mod slide;
