// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Caps on what a client can pile up in a surface. Nothing is released before a commit, so a
//! client that never commits could make the pending lists as long as it likes; and a commit adds
//! its lists to those of the state it is merged into, which nothing may empty for a long time (a
//! surface with no buffer, a synchronized child whose parent never commits), so the same caps hold
//! there too.

use super::*;

/// How many damage rectangles a surface keeps before the commit. Past it they become one that
/// covers the whole surface: the client loses nothing, only the detail of what changed.
pub(super) const MAX_PENDING_DAMAGE: usize = 1024;

/// How many frame callbacks a surface keeps before the commit. A client draws once per callback it
/// asked for, so one or two is normal; past it the oldest are answered and forgotten.
pub(super) const MAX_PENDING_FRAME_CALLBACKS: usize = 1024;

/// The side of the rectangle that stands for all of a surface. It is larger than any buffer and
/// small enough that scaling it does not overflow.
const WHOLE_SURFACE: i32 = 1 << 20;

pub(super) fn push_damage(list: &mut Vec<Damage>, damage: Damage) {
    if list.len() < MAX_PENDING_DAMAGE {
        list.push(damage);
        return;
    }
    list.clear();
    list.push(Damage::Surface(Rectangle::new(
        (0, 0).into(),
        (WHOLE_SURFACE, WHOLE_SURFACE).into(),
    )));
}

/// Keeps a frame callback. If the surface already has too many, the oldest is answered and let go
/// to make room: an object that is neither answered nor kept stays for as long as the client
/// lives. It is the oldest and not the new one because `done` ends the object, and a new object
/// cannot be ended while the request that made it is still being handled.
pub(super) fn keep_frame_callback(list: &mut Vec<WlCallback>, callback: WlCallback) {
    if list.len() >= MAX_PENDING_FRAME_CALLBACKS {
        list.remove(0).done(0);
    }
    list.push(callback);
}

/// Adds the damage of a commit to the state it is merged into, under the same cap as
/// [`push_damage`].
pub(super) fn merge_damage(into: &mut Vec<Damage>, damage: Vec<Damage>) {
    for damage in damage {
        push_damage(into, damage);
    }
}

/// Adds the frame callbacks of a commit to the state it is merged into. Past the cap the oldest are
/// answered and let go, as [`keep_frame_callback`] does. Ending them here is sound: a merge runs in
/// a commit, a `set_desync` or when a blocker lets go, and none of them makes a callback, so every
/// one of these was made by an earlier `frame` request.
pub(super) fn merge_frame_callbacks(into: &mut Vec<WlCallback>, callbacks: Vec<WlCallback>) {
    into.extend(callbacks);
    let excess = into.len().saturating_sub(MAX_PENDING_FRAME_CALLBACKS);
    for oldest in into.drain(..excess) {
        oldest.done(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{Buffer, Logical};

    fn surface(x: i32) -> Damage {
        Damage::Surface(Rectangle::<i32, Logical>::new((x, 0).into(), (1, 1).into()))
    }

    fn buffer(x: i32) -> Damage {
        Damage::Buffer(Rectangle::<i32, Buffer>::new((x, 0).into(), (1, 1).into()))
    }

    fn whole() -> Damage {
        Damage::Surface(Rectangle::new(
            (0, 0).into(),
            (WHOLE_SURFACE, WHOLE_SURFACE).into(),
        ))
    }

    /// The rectangle of the whole surface goes through what a commit does to the damage of a
    /// buffer scale as large as a client may ask for, with no overflow.
    #[test]
    fn the_whole_surface_is_turned_into_buffer_coordinates_with_an_extreme_scale() {
        use crate::utils::{Size, Transform};
        let Damage::Surface(rect) = whole() else {
            unreachable!("the whole surface is a damage of the surface");
        };
        let size: Size<i32, Logical> = (100, 100).into();
        for scale in [1, 2, 1_000_000, i32::MAX] {
            let in_buffer = rect.to_buffer(scale, Transform::Normal, &size);
            assert!(in_buffer.size.w > 0 && in_buffer.size.h > 0, "scale {scale}");
        }
    }

    #[test]
    fn damage_below_the_cap_is_kept_one_by_one_and_in_order() {
        let mut list = Vec::new();
        push_damage(&mut list, surface(1));
        push_damage(&mut list, buffer(2));
        assert_eq!(list, vec![surface(1), buffer(2)]);
    }

    #[test]
    fn the_last_rectangle_the_cap_allows_is_still_kept() {
        let mut list = Vec::new();
        for x in 0..MAX_PENDING_DAMAGE as i32 {
            push_damage(&mut list, surface(x));
        }
        assert_eq!(list.len(), MAX_PENDING_DAMAGE);
        assert_eq!(
            list[MAX_PENDING_DAMAGE - 1],
            surface(MAX_PENDING_DAMAGE as i32 - 1)
        );
    }

    #[test]
    fn one_rectangle_more_than_the_cap_makes_the_damage_the_whole_surface() {
        let mut list = Vec::new();
        for x in 0..=MAX_PENDING_DAMAGE as i32 {
            push_damage(&mut list, surface(x));
        }
        assert_eq!(list, vec![whole()]);
    }

    #[test]
    fn merged_damage_below_the_cap_is_appended_in_order() {
        let mut into = vec![surface(1)];
        merge_damage(&mut into, vec![buffer(2), surface(3)]);
        assert_eq!(into, vec![surface(1), buffer(2), surface(3)]);
    }

    #[test]
    fn merged_damage_stays_within_the_cap_and_covers_the_whole_surface() {
        let full = || (0..MAX_PENDING_DAMAGE as i32).map(surface).collect();
        let mut into = full();
        for _ in 0..3 {
            merge_damage(&mut into, full());
            assert!(into.len() <= MAX_PENDING_DAMAGE);
            assert_eq!(into[0], whole());
        }
    }

    #[test]
    fn the_damage_stays_within_the_cap_however_many_rectangles_come() {
        let mut list = Vec::new();
        for x in 0..(MAX_PENDING_DAMAGE as i32 * 10 + 7) {
            push_damage(&mut list, buffer(x));
            assert!(list.len() <= MAX_PENDING_DAMAGE);
        }
    }
}
