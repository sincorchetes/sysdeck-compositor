// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the wire timestamp conversion and of the barrier heap.

use rustix::fs::Timespec;

use super::{CommitTimerBarrierState, MAX_COMMIT_TIMER_BARRIERS, Timestamp, timestamp_from_wire};

fn far_future(offset: usize) -> Timestamp {
    Timestamp(Timespec {
        tv_sec: 1 << 40,
        tv_nsec: offset as i64,
    })
}

#[test]
fn the_barrier_heap_is_bounded_and_releases_the_earliest() {
    let mut state = CommitTimerBarrierState::default();
    let barriers: Vec<_> = (0..10_000).map(|i| state.register(far_future(i))).collect();

    assert_eq!(state.barriers.len(), MAX_COMMIT_TIMER_BARRIERS);
    let (released, held) = barriers.split_at(barriers.len() - MAX_COMMIT_TIMER_BARRIERS);
    assert!(released.iter().all(|barrier| barrier.is_signaled()));
    assert!(held.iter().all(|barrier| !barrier.is_signaled()));
    assert_eq!(
        state.next_deadline(),
        Some(far_future(10_000 - MAX_COMMIT_TIMER_BARRIERS))
    );
}

#[test]
fn a_heap_below_the_bound_releases_nothing_early() {
    let mut state = CommitTimerBarrierState::default();
    let barriers: Vec<_> = (0..MAX_COMMIT_TIMER_BARRIERS)
        .map(|i| state.register(far_future(i)))
        .collect();

    assert_eq!(state.barriers.len(), MAX_COMMIT_TIMER_BARRIERS);
    assert!(barriers.iter().all(|barrier| !barrier.is_signaled()));
}

#[test]
fn a_timestamp_inside_the_range_is_kept() {
    let timestamp = timestamp_from_wire(0, 5, 999_999_999).unwrap();
    assert_eq!(timestamp.0.tv_sec, 5);
    assert_eq!(timestamp.0.tv_nsec, 999_999_999);
}

#[test]
fn seconds_above_i64_max_are_refused() {
    assert!(timestamp_from_wire(0x8000_0000, 0, 0).is_none());
    assert!(timestamp_from_wire(u32::MAX, u32::MAX, 0).is_none());
    assert!(timestamp_from_wire(0x7FFF_FFFF, u32::MAX, 0).is_some());
}

#[test]
fn a_nanosecond_count_of_one_second_or_more_is_refused() {
    assert!(timestamp_from_wire(0, 0, 1_000_000_000).is_none());
    assert!(timestamp_from_wire(0, 0, u32::MAX).is_none());
}
