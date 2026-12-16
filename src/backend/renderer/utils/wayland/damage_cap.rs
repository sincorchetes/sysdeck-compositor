// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Capping the damage rectangles of a commit

use super::*;

/// The most damage rectangles one commit keeps. A client chooses how many it sends, and the cost of
/// handling them (one texture upload each, merging in the multi-gpu copy) grows with that number.
pub(super) const MAX_COMMIT_DAMAGE_RECTS: usize = 64;

/// Limits the damage of one commit to [`MAX_COMMIT_DAMAGE_RECTS`] rectangles.
///
/// Past the limit all the rectangles are replaced by their bounding box, which only makes the
/// compositor redraw more than it has to. Empty rectangles are dropped.
pub(super) fn cap_damage(
    damage: impl IntoIterator<Item = Rectangle<i32, BufferCoord>>,
) -> Vec<Rectangle<i32, BufferCoord>> {
    let mut kept = Vec::new();
    let mut bounding: Option<Rectangle<i32, BufferCoord>> = None;

    for rect in damage.into_iter().filter(|rect| !rect.is_empty()) {
        if let Some(bounding) = bounding.as_mut() {
            *bounding = bounding.merge(rect);
            continue;
        }
        kept.push(rect);
        if kept.len() > MAX_COMMIT_DAMAGE_RECTS {
            bounding = kept.drain(..).reduce(Rectangle::merge);
        }
    }

    match bounding {
        Some(bounding) => vec![bounding],
        None => kept,
    }
}

#[cfg(test)]
mod damage_cap_tests {
    use super::{MAX_COMMIT_DAMAGE_RECTS, cap_damage};
    use crate::utils::{Buffer as BufferCoord, Rectangle};

    pub(super) fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, BufferCoord> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    pub(super) fn keeps_the_rectangles_up_to_the_limit() {
        let damage = (0..MAX_COMMIT_DAMAGE_RECTS as i32)
            .map(|i| rect(i * 10, 0, 5, 5))
            .collect::<Vec<_>>();
        assert_eq!(cap_damage(damage.clone()), damage);
    }

    #[test]
    pub(super) fn one_rectangle_past_the_limit_gives_the_bounding_box() {
        let damage = (0..=MAX_COMMIT_DAMAGE_RECTS as i32)
            .map(|i| rect(i * 10, i * 2, 5, 5))
            .collect::<Vec<_>>();
        let last = MAX_COMMIT_DAMAGE_RECTS as i32;
        assert_eq!(cap_damage(damage), vec![rect(0, 0, last * 10 + 5, last * 2 + 5)]);
    }

    #[test]
    pub(super) fn a_hundred_thousand_rectangles_give_one() {
        let damage = (0..100_000).map(|i| rect(i % 1000, i / 1000, 1, 1));
        assert_eq!(cap_damage(damage), vec![rect(0, 0, 1000, 100)]);
    }

    #[test]
    pub(super) fn empty_rectangles_are_ignored() {
        let damage = vec![rect(5, 5, 0, 10), rect(0, 0, 4, 4), rect(900, 900, 10, 0)];
        assert_eq!(cap_damage(damage), vec![rect(0, 0, 4, 4)]);
    }
}
