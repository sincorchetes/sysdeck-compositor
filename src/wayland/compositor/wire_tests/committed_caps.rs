// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The caps of the pending state hold in the state a commit is merged into, too: nothing may
//! empty it for a long time, so a client that commits in a loop must not make it grow.

use super::*;
use crate::wayland::{compositor::Damage, wire::events_in};

// The caps of `handlers/pending_cap.rs`, written again so that a change of them is seen.
const CAP: usize = 1024;
const SET_DESYNC: u16 = 5;
const DONE: u16 = 0;
const ROUNDS: usize = 3;

/// One commit with as much damage as the pending state lets a client leave
fn commit_full_damage(wire: &mut Wire, surface: u32, request: u16) {
    for x in 0..CAP as i32 {
        wire.send(surface, request, &[x, 0, 1, 1]);
    }
    wire.send(surface, COMMIT, &[]);
}

fn covers_the_whole_surface(damage: &[Damage]) -> bool {
    matches!(damage.first(), Some(Damage::Surface(r)) if r.size.w > 100_000 && r.size.h > 100_000)
}

/// How long the damage of the current state is, and whether it stands for the whole surface
fn current_damage(wire: &mut Wire, surface: u32) -> (usize, bool) {
    wire.current(surface, |a| (a.damage.len(), covers_the_whole_surface(&a.damage)))
}

#[test]
fn damage_committed_again_and_again_on_a_surface_with_no_buffer_stays_bounded() {
    for request in [DAMAGE, DAMAGE_BUFFER] {
        let mut wire = Wire::new();
        let surface = wire.surface();

        for _ in 0..ROUNDS {
            commit_full_damage(&mut wire, surface, request);
        }

        let (kept, covers) = current_damage(&mut wire, surface);
        assert!(kept <= CAP, "{kept} rectangles kept");
        assert!(covers, "the whole surface covers what was lost");
    }
}

#[test]
fn damage_of_commits_below_the_cap_is_all_kept_in_the_current_state() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    for x in 0..3 {
        wire.send(surface, DAMAGE, &[x, 0, 1, 1]);
        wire.send(surface, COMMIT, &[]);
    }

    assert_eq!(current_damage(&mut wire, surface), (3, false));
}

#[test]
fn damage_of_a_desynchronized_child_stays_bounded() {
    let mut wire = Wire::new();
    let parent = wire.surface();
    let child = wire.surface();
    let subsurface = wire.subsurface(child, parent);
    wire.send(subsurface, SET_DESYNC, &[]);

    for _ in 0..ROUNDS {
        commit_full_damage(&mut wire, child, DAMAGE);
    }

    assert_eq!(wire.client.commits_seen(), ROUNDS);
    let (kept, covers) = current_damage(&mut wire, child);
    assert!(kept <= CAP, "{kept} rectangles kept");
    assert!(covers, "the whole surface covers what was lost");
}

#[test]
fn damage_of_a_synchronized_child_whose_parent_never_commits_stays_bounded() {
    // More commits than the queue of a surface holds, so the newest are merged together.
    const COMMITS: usize = 80;
    let mut wire = Wire::new();
    let parent = wire.surface();
    let child = wire.surface();
    wire.subsurface(child, parent);

    for _ in 0..COMMITS {
        commit_full_damage(&mut wire, child, DAMAGE);
    }

    let server = wire.server_surface(child);
    let queued: Vec<usize> = with_states(&server, |states| {
        let attributes = states.cached_state.get::<SurfaceAttributes>();
        attributes.queued().map(|state| state.damage.len()).collect()
    });
    assert!(queued.len() < COMMITS, "the queue merged no commits");
    assert!(
        queued.iter().all(|&kept| kept <= CAP),
        "{queued:?} rectangles queued"
    );

    wire.send(parent, COMMIT, &[]);
    let (kept, covers) = current_damage(&mut wire, child);
    assert!(kept <= CAP, "{kept} rectangles kept");
    assert!(covers, "the whole surface covers what was lost");
}

#[test]
fn frame_callbacks_committed_on_a_surface_with_no_role_answer_the_oldest() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let mut callbacks = Vec::new();
    for _ in 0..ROUNDS {
        callbacks.extend((0..CAP).map(|_| wire.client.make(surface, FRAME, &[], &[])));
        wire.send(surface, COMMIT, &[]);
    }

    // Taken first: reading the state takes the messages too.
    let messages = wire.client.messages();
    assert_eq!(wire.current(surface, |a| a.frame_callbacks.len()), CAP);
    assert_eq!(wire.client.protocol_error(), None);
    let (answered, kept) = callbacks.split_at(callbacks.len() - CAP);
    for callback in answered {
        assert_eq!(
            events_in(&messages, *callback),
            vec![(DONE, vec![0])],
            "callback {callback}"
        );
    }
    for callback in kept {
        assert!(events_in(&messages, *callback).is_empty(), "callback {callback}");
    }
}
