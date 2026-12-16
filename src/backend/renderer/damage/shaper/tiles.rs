// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tiles and split axes used to shape the damage.

use super::*;

/// Tile with the damage tracking information.
#[derive(Debug)]
pub(super) struct Tile {
    /// Bounding box for the given tile.
    pub(super) bbox: Rectangle<i32, Physical>,
    /// The accumulated damage in the tile.
    pub(super) damage: Option<Rectangle<i32, Physical>>,
    // To ensure that damage is constrained in tests.
    #[cfg(test)]
    pub(super) merged_tiles: i32,
}

/// Direction to split damage bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DamageSplitAxis {
    /// Split damage bounding box on x axis.
    X,
    /// Split damage bounding box on y axis.
    Y,
}

impl DamageSplitAxis {
    /// Invert the split direction.
    pub(super) fn invert(self) -> Self {
        match self {
            DamageSplitAxis::X => DamageSplitAxis::Y,
            DamageSplitAxis::Y => DamageSplitAxis::X,
        }
    }
}
