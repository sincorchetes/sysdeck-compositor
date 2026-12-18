// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! When a commit takes effect: by itself, with the parent, or when a blocker lets go

use std::sync::{Arc, Mutex};

use super::*;
use crate::wayland::compositor::{Blocker, BlockerState, add_blocker};

const SET_DESYNC: u16 = 5;
const MAX_QUEUED_TRANSACTIONS: usize = 256;

struct Held(Arc<Mutex<BlockerState>>);

impl Blocker for Held {
    fn state(&self) -> BlockerState {
        *self.0.lock().unwrap()
    }
}

/// A blocker on the surface, and the way to change its state
fn block(wire: &mut Wire, surface: u32) -> Arc<Mutex<BlockerState>> {
    let state = Arc::new(Mutex::new(BlockerState::Pending));
    let server = wire.server_surface(surface);
    add_blocker(&server, Held(state.clone()));
    state
}

/// Marks the surface as damaged and commits it
fn commit_with_damage(wire: &mut Wire, surface: u32) {
    wire.send(surface, DAMAGE, &[0, 0, 2, 2]);
    wire.send(surface, COMMIT, &[]);
}

fn damage_of(wire: &mut Wire, surface: u32) -> usize {
    wire.current(surface, |attributes| attributes.damage.len())
}

#[test]
fn a_surface_that_is_not_a_subsurface_commits_by_itself() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    commit_with_damage(&mut wire, surface);

    assert_eq!(wire.client.commits_seen(), 1);
    assert_eq!(damage_of(&mut wire, surface), 1);
}

#[test]
fn a_synchronized_child_takes_effect_with_its_parent() {
    let mut wire = Wire::new();
    let parent = wire.surface();
    let child = wire.surface();
    wire.subsurface(child, parent);

    commit_with_damage(&mut wire, child);
    assert_eq!(wire.client.commits_seen(), 0);
    assert_eq!(damage_of(&mut wire, child), 0);

    wire.send(parent, COMMIT, &[]);

    assert_eq!(wire.client.commits_seen(), 2);
    assert_eq!(damage_of(&mut wire, child), 1);
}

#[test]
fn a_desynchronized_child_commits_by_itself_and_not_again_with_its_parent() {
    let mut wire = Wire::new();
    let parent = wire.surface();
    let child = wire.surface();
    let subsurface = wire.subsurface(child, parent);
    wire.send(subsurface, SET_DESYNC, &[]);

    commit_with_damage(&mut wire, child);
    assert_eq!(wire.client.commits_seen(), 1);
    assert_eq!(damage_of(&mut wire, child), 1);

    wire.send(parent, COMMIT, &[]);

    assert_eq!(
        wire.client.commits_seen(),
        2,
        "only the parent, not the child again"
    );
}

#[test]
fn a_parent_that_is_not_synchronized_takes_its_synchronized_grandchildren_with_it() {
    let mut wire = Wire::new();
    let root = wire.surface();
    let middle = wire.surface();
    let leaf = wire.surface();
    let middle_subsurface = wire.subsurface(middle, root);
    wire.subsurface(leaf, middle);
    wire.send(middle_subsurface, SET_DESYNC, &[]);

    commit_with_damage(&mut wire, leaf);
    assert_eq!(wire.client.commits_seen(), 0);

    wire.send(middle, COMMIT, &[]);

    assert_eq!(damage_of(&mut wire, leaf), 1);
    assert_eq!(wire.client.commits_seen(), 2);
}

#[test]
fn a_child_of_a_synchronized_subsurface_waits_for_the_root_even_if_it_is_desynchronized() {
    let mut wire = Wire::new();
    let root = wire.surface();
    let middle = wire.surface();
    let leaf = wire.surface();
    wire.subsurface(middle, root);
    let leaf_subsurface = wire.subsurface(leaf, middle);
    wire.send(leaf_subsurface, SET_DESYNC, &[]);

    commit_with_damage(&mut wire, leaf);
    wire.send(middle, COMMIT, &[]);
    assert_eq!(wire.client.commits_seen(), 0);

    wire.send(root, COMMIT, &[]);

    assert_eq!(wire.client.commits_seen(), 3);
    assert_eq!(damage_of(&mut wire, leaf), 1);
}

#[test]
fn a_commit_behind_a_blocker_holds_the_ones_that_follow_on_the_same_surface() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let state = block(&mut wire, surface);
    commit_with_damage(&mut wire, surface);

    commit_with_damage(&mut wire, surface);
    wire.client.blockers_cleared();
    assert_eq!(wire.client.commits_seen(), 0);

    *state.lock().unwrap() = BlockerState::Released;
    wire.client.blockers_cleared();

    assert_eq!(wire.client.commits_seen(), 2);
}

#[test]
fn a_commit_behind_a_blocker_does_not_hold_another_surface() {
    let mut wire = Wire::new();
    let held = wire.surface();
    let free = wire.surface();
    block(&mut wire, held);
    commit_with_damage(&mut wire, held);

    commit_with_damage(&mut wire, free);

    assert_eq!(wire.client.commits_seen(), 1);
    assert_eq!(damage_of(&mut wire, free), 1);
    assert_eq!(damage_of(&mut wire, held), 0);
}

#[test]
fn a_cancelled_blocker_drops_the_commit() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let state = block(&mut wire, surface);
    commit_with_damage(&mut wire, surface);

    *state.lock().unwrap() = BlockerState::Cancelled;
    wire.client.blockers_cleared();

    assert_eq!(wire.client.commits_seen(), 0);
}

#[test]
fn a_client_that_never_lets_go_of_a_blocker_has_a_cap_on_the_commits_held() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let blocked = Arc::new(Mutex::new(BlockerState::Pending));
    let server = wire.server_surface(surface);
    for _ in 0..MAX_QUEUED_TRANSACTIONS + 44 {
        add_blocker(&server, Held(blocked.clone()));
        wire.send(surface, COMMIT, &[]);
    }

    *blocked.lock().unwrap() = BlockerState::Released;
    wire.client.blockers_cleared();

    assert_eq!(wire.client.commits_seen(), MAX_QUEUED_TRANSACTIONS);
}
