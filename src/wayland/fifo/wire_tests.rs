// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_fifo_manager_v1` through a fake client

use super::{FifoBarrierCachedState, FifoCachedState};
use crate::wayland::{compositor::with_states, fuzz::client::FuzzClient};

const MANAGER_DESTROY: u16 = 0;
const GET_FIFO: u16 = 1;
const SET_BARRIER: u16 = 0;
const WAIT_BARRIER: u16 = 1;
const FIFO_DESTROY: u16 = 2;
const SURFACE_DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const SET_BUFFER_SCALE: u16 = 8;
const ALREADY_EXISTS: u32 = 0;
const SURFACE_DESTROYED: u32 = 0;

struct Queueing {
    client: FuzzClient,
    manager: u32,
    surface: u32,
    fifo: u32,
}

impl Queueing {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("wp_fifo_manager_v1")[0];
        let surface = client.new_surface();
        let fifo = client.make(manager, GET_FIFO, &[], &[surface]);
        client.messages();
        Self {
            client,
            manager,
            surface,
            fifo,
        }
    }

    fn commit(&mut self) {
        self.client.send(self.surface, COMMIT, &[]);
    }

    /// A commit that sets the scale of the buffer, to see whether it took effect
    fn commit_scale(&mut self, scale: u32) {
        self.client.send(self.surface, SET_BUFFER_SCALE, &[scale]);
        self.commit();
    }

    fn scale(&mut self) -> i32 {
        self.client.current_buffer_scale(self.surface)
    }

    fn flags(&mut self, current: bool) -> FifoCachedState {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            let mut guard = states.cached_state.get::<FifoCachedState>();
            *if current { guard.current() } else { guard.pending() }
        })
    }

    fn has_barrier(&mut self, current: bool) -> bool {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            let mut guard = states.cached_state.get::<FifoBarrierCachedState>();
            if current { guard.current() } else { guard.pending() }
                .barrier
                .is_some()
        })
    }

    /// The compositor shows the frame of the barrier, so the commits that wait for it go on
    fn signal_current_barrier(&mut self) {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            let barrier = states
                .cached_state
                .get::<FifoBarrierCachedState>()
                .current()
                .barrier
                .take()
                .expect("a barrier");
            barrier.signal();
        });
        self.client.blockers_cleared();
    }
}

#[test]
fn a_fifo_object_is_created_for_a_surface() {
    let mut queue = Queueing::new();
    assert!(queue.client.protocol_error().is_none());
    assert!(!queue.flags(false).set_barrier);
    assert!(!queue.flags(false).wait_barrier);
}

#[test]
fn a_second_fifo_object_for_the_same_surface_is_an_error_of_the_manager() {
    let mut queue = Queueing::new();
    queue.client.make(queue.manager, GET_FIFO, &[], &[queue.surface]);
    assert_eq!(
        queue.client.protocol_error(),
        Some((queue.manager, ALREADY_EXISTS))
    );
}

#[test]
fn a_new_fifo_object_is_allowed_after_the_first_is_destroyed() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, FIFO_DESTROY, &[]);
    queue.client.make(queue.manager, GET_FIFO, &[], &[queue.surface]);
    assert!(queue.client.protocol_error().is_none());
}

#[test]
fn a_fifo_object_outlives_its_manager() {
    let mut queue = Queueing::new();
    queue.client.send(queue.manager, MANAGER_DESTROY, &[]);
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    assert!(queue.client.protocol_error().is_none());
    assert!(queue.flags(false).set_barrier);
}

#[test]
fn the_requests_wait_for_the_commit_and_then_are_spent() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    queue.client.send(queue.fifo, WAIT_BARRIER, &[]);
    assert!(queue.flags(false).set_barrier);
    assert!(queue.flags(false).wait_barrier);
    assert!(!queue.flags(true).set_barrier);

    queue.commit();
    assert!(!queue.flags(false).set_barrier);
    assert!(!queue.flags(false).wait_barrier);
    assert!(queue.flags(true).set_barrier);
    assert!(queue.flags(true).wait_barrier);
}

#[test]
fn a_commit_that_sets_a_barrier_leaves_one_for_the_compositor_to_signal() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    assert!(!queue.has_barrier(true));
    queue.commit();
    assert!(queue.has_barrier(true));
    assert!(queue.client.protocol_error().is_none());
}

#[test]
fn a_commit_that_does_not_set_a_barrier_leaves_none() {
    let mut queue = Queueing::new();
    queue.commit();
    assert!(!queue.has_barrier(true));
    assert!(!queue.has_barrier(false));
}

#[test]
fn a_commit_that_waits_is_held_until_the_barrier_is_signaled() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    queue.commit();
    assert_eq!(queue.scale(), 1);

    queue.client.send(queue.fifo, WAIT_BARRIER, &[]);
    queue.commit_scale(2);
    assert_eq!(queue.scale(), 1);
    queue.client.blockers_cleared();
    assert_eq!(queue.scale(), 1);

    queue.signal_current_barrier();
    assert_eq!(queue.scale(), 2);
    assert!(queue.client.protocol_error().is_none());
}

#[test]
fn a_commit_that_waits_with_no_barrier_set_goes_through() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, WAIT_BARRIER, &[]);
    queue.commit_scale(3);
    assert_eq!(queue.scale(), 3);
}

#[test]
fn a_commit_that_does_not_wait_goes_through_even_with_a_barrier_pending() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    queue.commit();
    queue.commit_scale(2);
    assert_eq!(queue.scale(), 2);
}

#[test]
fn a_commit_that_waits_for_a_barrier_already_signaled_goes_through() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    queue.commit();
    let surface = queue.client.server_surface(queue.surface);
    with_states(&surface, |states| {
        let mut guard = states.cached_state.get::<FifoBarrierCachedState>();
        guard.current().barrier.as_ref().expect("a barrier").signal();
    });

    queue.client.send(queue.fifo, WAIT_BARRIER, &[]);
    queue.commit_scale(2);
    assert_eq!(queue.scale(), 2);
}

#[test]
fn a_commit_that_waits_and_sets_a_barrier_waits_for_the_old_one_and_leaves_a_new_one() {
    let mut queue = Queueing::new();
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    queue.commit();

    queue.client.send(queue.fifo, WAIT_BARRIER, &[]);
    queue.client.send(queue.fifo, SET_BARRIER, &[]);
    queue.commit_scale(2);
    assert_eq!(queue.scale(), 1);

    queue.signal_current_barrier();
    assert_eq!(queue.scale(), 2);
    assert!(queue.has_barrier(true));
}

#[test]
fn the_requests_after_the_surface_is_destroyed_are_a_surface_destroyed_error() {
    for request in [SET_BARRIER, WAIT_BARRIER] {
        let mut queue = Queueing::new();
        queue.client.send(queue.surface, SURFACE_DESTROY, &[]);
        queue.client.messages();
        queue.client.send(queue.fifo, request, &[]);
        assert_eq!(
            queue.client.protocol_error(),
            Some((queue.fifo, SURFACE_DESTROYED)),
            "{request}"
        );
    }
}

#[test]
fn destroying_the_fifo_object_after_the_surface_is_fine() {
    let mut queue = Queueing::new();
    queue.client.send(queue.surface, SURFACE_DESTROY, &[]);
    queue.client.send(queue.fifo, FIFO_DESTROY, &[]);
    assert!(queue.client.protocol_error().is_none());
}
