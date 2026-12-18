// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo
//! What the compositor keeps for a client: its scale, and the changes a blocker holds back

use std::sync::{Arc, Mutex, atomic::Ordering};

use super::*;
use crate::wayland::compositor::{Blocker, BlockerState, add_blocker};

struct TestBlocker(Arc<Mutex<BlockerState>>);

impl Blocker for TestBlocker {
    fn state(&self) -> BlockerState {
        *self.0.lock().unwrap()
    }
}

#[test]
fn a_client_has_the_scale_of_one_until_it_is_set() {
    let wire = Wire::new();

    assert_eq!(wire.client.compositor_client_state().client_scale(), 1.0);
}

#[test]
fn the_scale_of_a_client_is_kept() {
    let wire = Wire::new();

    wire.client.compositor_client_state().set_client_scale(1.5);

    assert_eq!(wire.client.compositor_client_state().client_scale(), 1.5);
}

#[test]
fn the_shared_scale_follows_the_one_of_the_client() {
    let wire = Wire::new();
    let shared = wire.client.compositor_client_state().clone_client_scale();

    wire.client.compositor_client_state().set_client_scale(3.0);

    assert_eq!(shared.load(Ordering::Acquire), 3.0);
}

#[test]
fn a_commit_held_by_a_blocker_waits_until_it_is_cleared() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let server = wire.server_surface(surface);
    let state = Arc::new(Mutex::new(BlockerState::Pending));
    add_blocker(&server, TestBlocker(state.clone()));
    wire.send(surface, DAMAGE, &[0, 0, 2, 2]);

    wire.send(surface, COMMIT, &[]);

    assert_eq!(wire.client.commits_seen(), 0);
    assert_eq!(wire.current(surface, |a| a.damage.len()), 0);

    *state.lock().unwrap() = BlockerState::Released;
    wire.client.blockers_cleared();

    assert_eq!(wire.client.commits_seen(), 1);
    assert_eq!(wire.current(surface, |a| a.damage.len()), 1);
}

#[test]
fn a_blocker_that_is_still_pending_keeps_holding_the_commit() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let server = wire.server_surface(surface);
    add_blocker(&server, TestBlocker(Arc::new(Mutex::new(BlockerState::Pending))));
    wire.send(surface, COMMIT, &[]);

    wire.client.blockers_cleared();

    assert_eq!(wire.client.commits_seen(), 0);
}
