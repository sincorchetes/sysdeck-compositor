// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_commit_timing_manager_v1` through a fake client

use rustix::fs::Timespec;

use super::{CommitTimerBarrierStateUserData, CommitTimerStateUserData, Timestamp};
use crate::wayland::{compositor::with_states, fuzz::client::FuzzClient};

mod bounds;

const MANAGER_DESTROY: u16 = 0;
const GET_TIMER: u16 = 1;
const SET_TIMESTAMP: u16 = 0;
const TIMER_DESTROY: u16 = 1;
const SURFACE_DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const SET_BUFFER_SCALE: u16 = 8;
const COMMIT_TIMER_EXISTS: u32 = 0;
const INVALID_TIMESTAMP: u32 = 0;
const TIMESTAMP_EXISTS: u32 = 1;
const SURFACE_DESTROYED: u32 = 2;

fn at(seconds: i64, nanoseconds: i64) -> Timestamp {
    Timestamp(Timespec {
        tv_sec: seconds,
        tv_nsec: nanoseconds,
    })
}

struct Timing {
    client: FuzzClient,
    manager: u32,
    surface: u32,
    timer: u32,
}

impl Timing {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("wp_commit_timing_manager_v1")[0];
        let surface = client.new_surface();
        let timer = client.make(manager, GET_TIMER, &[], &[surface]);
        client.messages();
        Self {
            client,
            manager,
            surface,
            timer,
        }
    }

    fn timestamp(&mut self, seconds: u64, nanoseconds: u32) {
        self.client.send(
            self.timer,
            SET_TIMESTAMP,
            &[(seconds >> 32) as u32, seconds as u32, nanoseconds],
        );
    }

    fn commit_scale(&mut self, scale: u32) {
        self.client.send(self.surface, SET_BUFFER_SCALE, &[scale]);
        self.client.send(self.surface, COMMIT, &[]);
    }

    fn scale(&mut self) -> i32 {
        self.client.current_buffer_scale(self.surface)
    }

    fn requested(&mut self) -> Option<Timestamp> {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            states
                .data_map
                .get::<CommitTimerStateUserData>()
                .and_then(|state| state.borrow().timestamp)
        })
    }

    fn next_deadline(&mut self) -> Option<Timestamp> {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            states
                .data_map
                .get::<CommitTimerBarrierStateUserData>()
                .and_then(|state| state.lock().unwrap().next_deadline())
        })
    }

    /// The compositor shows the frames that are due at `deadline`; whether a commit was released
    fn deadline_passes(&mut self, deadline: Timestamp) -> bool {
        let surface = self.client.server_surface(self.surface);
        let released = with_states(&surface, |states| {
            states
                .data_map
                .get::<CommitTimerBarrierStateUserData>()
                .is_some_and(|state| state.lock().unwrap().signal_until(deadline))
        });
        self.client.blockers_cleared();
        released
    }
}

#[test]
fn a_timer_is_created_for_a_surface() {
    let mut timing = Timing::new();
    assert!(timing.client.protocol_error().is_none());
    assert!(timing.requested().is_none());
}

#[test]
fn a_second_timer_for_the_same_surface_is_an_error_of_the_manager() {
    let mut timing = Timing::new();
    timing
        .client
        .make(timing.manager, GET_TIMER, &[], &[timing.surface]);
    assert_eq!(
        timing.client.protocol_error(),
        Some((timing.manager, COMMIT_TIMER_EXISTS))
    );
}

#[test]
fn a_new_timer_is_allowed_after_the_first_is_destroyed() {
    let mut timing = Timing::new();
    timing.client.send(timing.timer, TIMER_DESTROY, &[]);
    timing
        .client
        .make(timing.manager, GET_TIMER, &[], &[timing.surface]);
    assert!(timing.client.protocol_error().is_none());
}

#[test]
fn a_timer_outlives_its_manager() {
    let mut timing = Timing::new();
    timing.client.send(timing.manager, MANAGER_DESTROY, &[]);
    timing.timestamp(5, 6);
    assert!(timing.client.protocol_error().is_none());
    assert_eq!(timing.requested(), Some(at(5, 6)));
}

#[test]
fn the_timestamp_is_kept_with_its_seconds_and_nanoseconds() {
    let mut timing = Timing::new();
    timing.timestamp((3 << 32) + 7, 999_999_999);
    assert_eq!(timing.requested(), Some(at((3 << 32) + 7, 999_999_999)));
    assert!(timing.client.protocol_error().is_none());
}

#[test]
fn a_timestamp_out_of_range_is_an_invalid_timestamp() {
    for (high, low, nanoseconds) in [(0x8000_0000, 0, 0), (0, 0, 1_000_000_000), (0, 1, u32::MAX)] {
        let mut timing = Timing::new();
        timing
            .client
            .send(timing.timer, SET_TIMESTAMP, &[high, low, nanoseconds]);
        assert_eq!(
            timing.client.protocol_error(),
            Some((timing.timer, INVALID_TIMESTAMP)),
            "{high} {low} {nanoseconds}"
        );
    }
}

#[test]
fn a_second_timestamp_for_the_same_commit_is_an_error() {
    let mut timing = Timing::new();
    timing.timestamp(10, 0);
    timing.timestamp(20, 0);
    assert_eq!(
        timing.client.protocol_error(),
        Some((timing.timer, TIMESTAMP_EXISTS))
    );
}

#[test]
fn the_timestamp_is_spent_by_the_commit_and_a_new_one_is_allowed() {
    let mut timing = Timing::new();
    timing.timestamp(10, 0);
    timing.client.send(timing.surface, COMMIT, &[]);
    assert!(timing.requested().is_none());
    timing.timestamp(20, 0);
    assert!(timing.client.protocol_error().is_none());
}

#[test]
fn a_commit_with_a_timestamp_is_held_until_its_time_comes() {
    let mut timing = Timing::new();
    timing.timestamp(100, 500);
    timing.commit_scale(2);
    assert_eq!(timing.scale(), 1);
    assert_eq!(timing.next_deadline(), Some(at(100, 500)));

    assert!(!timing.deadline_passes(at(100, 499)));
    assert_eq!(timing.scale(), 1);
    assert!(!timing.deadline_passes(at(99, 999_999_999)));
    assert_eq!(timing.scale(), 1);

    assert!(timing.deadline_passes(at(100, 500)));
    assert_eq!(timing.scale(), 2);
    assert_eq!(timing.next_deadline(), None);
    assert!(timing.client.protocol_error().is_none());
}

#[test]
fn a_commit_with_a_timestamp_is_released_by_a_later_time() {
    let mut timing = Timing::new();
    timing.timestamp(100, 0);
    timing.commit_scale(2);
    assert!(timing.deadline_passes(at(101, 0)));
    assert_eq!(timing.scale(), 2);
}

#[test]
fn the_earliest_of_the_timestamps_comes_first() {
    let mut timing = Timing::new();
    timing.timestamp(300, 0);
    timing.commit_scale(2);
    timing.timestamp(200, 0);
    timing.commit_scale(3);
    assert_eq!(timing.next_deadline(), Some(at(200, 0)));
    assert!(timing.deadline_passes(at(250, 0)));
    assert_eq!(timing.next_deadline(), Some(at(300, 0)));
}

#[test]
fn a_commit_without_a_timestamp_is_not_held() {
    let mut timing = Timing::new();
    timing.commit_scale(4);
    assert_eq!(timing.scale(), 4);
    assert!(timing.next_deadline().is_none());
}

#[test]
fn a_timestamp_after_the_surface_is_destroyed_is_a_surface_destroyed_error() {
    let mut timing = Timing::new();
    timing.client.send(timing.surface, SURFACE_DESTROY, &[]);
    timing.client.messages();
    timing.timestamp(1, 1);
    assert_eq!(
        timing.client.protocol_error(),
        Some((timing.timer, SURFACE_DESTROYED))
    );
}

#[test]
fn destroying_the_timer_after_the_surface_is_fine() {
    let mut timing = Timing::new();
    timing.client.send(timing.surface, SURFACE_DESTROY, &[]);
    timing.client.send(timing.timer, TIMER_DESTROY, &[]);
    assert!(timing.client.protocol_error().is_none());
}
