// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ext_session_lock_v1` through a fake client: locking the session and covering the outputs

mod acks;

use crate::wayland::{
    fuzz::{LOCK_SURFACE_SIZE, LockCall, client::FuzzClient},
    wire::events_in,
};

pub(super) const MANAGER_DESTROY: u16 = 0;
pub(super) const LOCK: u16 = 1;
pub(super) const LOCK_DESTROY: u16 = 0;
pub(super) const GET_LOCK_SURFACE: u16 = 1;
pub(super) const UNLOCK_AND_DESTROY: u16 = 2;
pub(super) const SURFACE_DESTROY: u16 = 0;
pub(super) const ACK_CONFIGURE: u16 = 1;
pub(super) const LOCKED: u16 = 0;
pub(super) const FINISHED: u16 = 1;
pub(super) const CONFIGURE: u16 = 0;
pub(super) const INVALID_DESTROY: u32 = 0;
pub(super) const INVALID_UNLOCK: u32 = 1;
pub(super) const ROLE: u32 = 2;
pub(super) const DUPLICATE_OUTPUT: u32 = 3;
pub(super) const ALREADY_CONSTRUCTED: u32 = 4;
pub(super) const COMMIT_BEFORE_FIRST_ACK: u32 = 0;
pub(super) const NULL_BUFFER: u32 = 1;
pub(super) const DIMENSIONS_MISMATCH: u32 = 2;
pub(super) const ATTACH: u16 = 1;
pub(super) const COMMIT: u16 = 6;

/// A client with the session lock manager
pub(super) struct Locking {
    pub(super) client: FuzzClient,
    pub(super) manager: u32,
    pub(super) output: u32,
}

impl Locking {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("ext_session_lock_manager_v1")[0];
        let output = client.objects_of("wl_output")[0];
        client.messages();
        Self {
            client,
            manager,
            output,
        }
    }

    pub(super) fn lock(&mut self) -> u32 {
        self.client.make(self.manager, LOCK, &[], &[])
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    /// A lock surface of a new surface for the output; gives (wl_surface, ext_session_lock_surface)
    pub(super) fn cover(&mut self, lock: u32) -> (u32, u32) {
        let surface = self.client.new_surface();
        let lock_surface = self
            .client
            .make(lock, GET_LOCK_SURFACE, &[], &[surface, self.output]);
        (surface, lock_surface)
    }

    /// The serial of the first configure of a lock surface
    pub(super) fn serial(&mut self, lock_surface: u32) -> u32 {
        let events = self.events(lock_surface);
        let (_, words) = events
            .iter()
            .find(|(opcode, _)| *opcode == CONFIGURE)
            .expect("a configure");
        words[0]
    }
}

#[test]
fn a_lock_that_the_compositor_confirms_is_told_to_the_client() {
    let mut locking = Locking::new();

    let lock = locking.lock();

    assert_eq!(locking.client.lock_calls(), vec![LockCall::Lock]);
    assert_eq!(locking.events(lock), vec![(LOCKED, vec![])]);
}

#[test]
fn a_lock_that_the_compositor_refuses_is_finished() {
    let mut locking = Locking::new();
    locking.client.refuse_locks();

    let lock = locking.lock();

    assert_eq!(locking.events(lock), vec![(FINISHED, vec![])]);
}

#[test]
fn a_lock_surface_is_given_to_the_compositor_and_configured_with_its_size() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    locking.client.messages();

    let (surface, lock_surface) = locking.cover(lock);

    assert_eq!(
        locking.client.lock_calls(),
        vec![LockCall::Lock, LockCall::NewSurface]
    );
    let events = locking.events(lock_surface);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1[1..], [LOCK_SURFACE_SIZE.0, LOCK_SURFACE_SIZE.1]);
    let surfaces = locking.client.lock_surfaces();
    assert_eq!(surfaces.len(), 1);
    assert!(surfaces[0].alive());
    assert_eq!(
        wayland_server::Resource::id(surfaces[0].wl_surface()).protocol_id(),
        surface
    );
    assert!(surfaces[0] == surfaces[0].clone());
}

#[test]
fn an_output_can_have_one_lock_surface() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    locking.cover(lock);
    locking.client.messages();

    locking.cover(lock);

    assert_eq!(locking.client.protocol_error(), Some((lock, DUPLICATE_OUTPUT)));
}

#[test]
fn a_surface_with_a_role_or_a_buffer_cannot_be_a_lock_surface() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let surface = locking.client.new_surface();
    let server = locking
        .client
        .resource::<wayland_server::protocol::wl_surface::WlSurface>(surface);
    crate::wayland::compositor::give_role(&server, "another").unwrap();
    locking
        .client
        .make(lock, GET_LOCK_SURFACE, &[], &[surface, locking.output]);
    assert_eq!(locking.client.protocol_error(), Some((lock, ROLE)));

    let mut locking = Locking::new();
    let lock = locking.lock();
    let surface = locking.client.new_surface();
    let buffer = locking.client.shm_buffer(4, 4);
    locking.client.send(surface, ATTACH, &[buffer, 0, 0]);
    locking
        .client
        .make(lock, GET_LOCK_SURFACE, &[], &[surface, locking.output]);
    assert_eq!(locking.client.protocol_error(), Some((lock, ALREADY_CONSTRUCTED)));
}

#[test]
fn a_commit_before_the_first_ack_is_a_protocol_error() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (surface, lock_surface) = locking.cover(lock);

    locking.client.send(surface, COMMIT, &[]);

    assert_eq!(
        locking.client.protocol_error(),
        Some((lock_surface, COMMIT_BEFORE_FIRST_ACK))
    );
}

#[test]
fn a_buffer_of_the_size_that_was_acknowledged_maps_the_lock_surface() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (surface, lock_surface) = locking.cover(lock);
    let serial = locking.serial(lock_surface);
    locking.client.send(lock_surface, ACK_CONFIGURE, &[serial]);
    let buffer = locking
        .client
        .shm_buffer(LOCK_SURFACE_SIZE.0 as i32, LOCK_SURFACE_SIZE.1 as i32);
    locking.client.send(surface, ATTACH, &[buffer, 0, 0]);

    locking.client.send(surface, COMMIT, &[]);
    locking.client.messages();

    assert_eq!(locking.client.protocol_error(), None);
    let lock_surface_handle = locking.client.lock_surfaces().remove(0);
    assert!(lock_surface_handle.with_committed_state(|state| state.is_some()));
}

#[test]
fn a_buffer_of_another_size_is_a_protocol_error() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (surface, lock_surface) = locking.cover(lock);
    let serial = locking.serial(lock_surface);
    locking.client.send(lock_surface, ACK_CONFIGURE, &[serial]);
    let buffer = locking.client.shm_buffer(10, 10);
    locking.client.send(surface, ATTACH, &[buffer, 0, 0]);

    locking.client.send(surface, COMMIT, &[]);

    assert_eq!(
        locking.client.protocol_error(),
        Some((lock_surface, DIMENSIONS_MISMATCH))
    );
}

#[test]
fn a_null_buffer_is_a_protocol_error() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (surface, lock_surface) = locking.cover(lock);
    let serial = locking.serial(lock_surface);
    locking.client.send(lock_surface, ACK_CONFIGURE, &[serial]);
    locking.client.send(surface, ATTACH, &[0, 0, 0]);

    locking.client.send(surface, COMMIT, &[]);

    assert_eq!(locking.client.protocol_error(), Some((lock_surface, NULL_BUFFER)));
}

#[test]
fn a_client_that_has_the_lock_unlocks_and_the_compositor_is_told() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    locking.client.messages();

    locking.client.send(lock, UNLOCK_AND_DESTROY, &[]);
    locking.client.messages();

    assert_eq!(locking.client.protocol_error(), None);
    assert_eq!(
        locking.client.lock_calls(),
        vec![LockCall::Lock, LockCall::Unlock]
    );
}

#[test]
fn unlocking_a_session_that_is_not_locked_is_a_protocol_error() {
    let mut locking = Locking::new();
    locking.client.refuse_locks();
    let lock = locking.lock();
    locking.client.messages();

    locking.client.send(lock, UNLOCK_AND_DESTROY, &[]);

    assert_eq!(locking.client.protocol_error(), Some((lock, INVALID_UNLOCK)));
}

#[test]
fn the_lock_surface_and_the_manager_can_be_destroyed() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (_, lock_surface) = locking.cover(lock);
    locking.client.messages();

    locking.client.send(lock_surface, SURFACE_DESTROY, &[]);
    locking.client.send(locking.manager, MANAGER_DESTROY, &[]);
    locking.client.messages();

    assert_eq!(locking.client.protocol_error(), None);
}

pub(super) const INVALID_SERIAL: u32 = 3;

/// A lock surface that the compositor configured twice: the serials of the two configures
pub(super) fn configured_twice(locking: &mut Locking) -> (u32, u32, u32) {
    let lock = locking.lock();
    let (_, lock_surface) = locking.cover(lock);
    let first = locking.serial(lock_surface);
    let handle = locking.client.lock_surfaces().remove(0);
    handle.with_pending_state(|state| state.size = Some((10, 10).into()));
    handle.send_configure();
    let second = locking.serial(lock_surface);
    (lock_surface, first, second)
}
