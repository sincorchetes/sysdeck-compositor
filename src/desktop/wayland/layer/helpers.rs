// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Exclusive zones and ranks of the layers

use super::*;

/// The exclusive zone a client asked for, as a length: what does not fit in an `i32` is the most there is
pub(super) fn exclusive_amount(amount: u32) -> i32 {
    i32::try_from(amount).unwrap_or(i32::MAX)
}

/// How high a layer is in the stack: the higher, the closer to the viewer
pub(crate) fn layer_rank(layer: WlrLayer) -> u8 {
    match layer {
        WlrLayer::Background => 0,
        WlrLayer::Bottom => 1,
        WlrLayer::Top => 2,
        WlrLayer::Overlay => 3,
    }
}

pub(super) fn effective_exclusive_edge(data: &LayerSurfaceCachedState) -> Option<Anchor> {
    data.exclusive_edge
        .or_else(|| implied_exclusive_edge_for_anchor(data.anchor))
}

pub(super) fn implied_exclusive_edge_for_anchor(anchor: Anchor) -> Option<Anchor> {
    match anchor.bits().count_ones() {
        0 | 2 | 4 => None,
        1 => Some(anchor),
        3 => Some(match anchor.complement() {
            Anchor::TOP => Anchor::BOTTOM,
            Anchor::BOTTOM => Anchor::TOP,
            Anchor::LEFT => Anchor::RIGHT,
            Anchor::RIGHT => Anchor::LEFT,
            _ => unreachable!(),
        }),
        _ => unreachable!(),
    }
}
