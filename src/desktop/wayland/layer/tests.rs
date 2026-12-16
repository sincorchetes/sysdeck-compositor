// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the layer map

use super::*;

#[test]
fn an_exclusive_zone_above_i32_max_is_the_most_there_is_not_a_negative_one() {
    assert_eq!(exclusive_amount(40), 40);
    assert_eq!(exclusive_amount(i32::MAX as u32), i32::MAX);
    assert_eq!(exclusive_amount(u32::MAX), i32::MAX);
}

#[test]
fn layers_are_ranked_from_the_background_to_the_overlay() {
    let layers = [
        WlrLayer::Background,
        WlrLayer::Bottom,
        WlrLayer::Top,
        WlrLayer::Overlay,
    ];
    let ranks: Vec<u8> = layers.into_iter().map(layer_rank).collect();
    assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn test_implied_exclusive_edge() {
    assert_eq!(implied_exclusive_edge_for_anchor(Anchor::empty()), None);
    assert_eq!(implied_exclusive_edge_for_anchor(Anchor::all()), None);
    assert_eq!(
        implied_exclusive_edge_for_anchor(Anchor::BOTTOM | Anchor::LEFT),
        None
    );
    assert_eq!(
        implied_exclusive_edge_for_anchor(Anchor::BOTTOM),
        Some(Anchor::BOTTOM)
    );
    assert_eq!(
        implied_exclusive_edge_for_anchor(Anchor::LEFT | Anchor::TOP | Anchor::RIGHT),
        Some(Anchor::TOP)
    );
}
