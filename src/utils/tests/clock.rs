// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{cmp::Ordering, time::Duration};

use proptest::prelude::*;
use rustix::time::{ClockId, Timespec};

use crate::utils::{Clock, Monotonic, Realtime, Time};

type T = Time<Monotonic>;

fn at(secs: u64, nanos: u32) -> T {
    T::from(Duration::new(secs, nanos))
}

#[test]
fn a_clock_knows_its_id_and_never_goes_back() {
    let monotonic = Clock::<Monotonic>::new();
    assert_eq!(monotonic.id(), ClockId::Monotonic);
    assert_eq!(Clock::<Realtime>::new().id(), ClockId::Realtime);

    let first = monotonic.now();
    let second = monotonic.now();
    assert!(second >= first);
    assert!(Duration::from(first) > Duration::ZERO);
}

#[test]
fn the_time_converts_to_and_from_a_timespec_and_a_duration() {
    let time = at(12, 345);
    let timespec = Timespec::from(time);
    assert_eq!((timespec.tv_sec, timespec.tv_nsec), (12, 345));
    assert_eq!(
        Time::<Realtime>::from(timespec),
        Time::<Realtime>::from(Timespec::from(time))
    );
    assert_eq!(Duration::from(time), Duration::new(12, 345));
}

#[test]
fn the_time_in_microseconds_and_milliseconds() {
    let time = at(3, 456_789_999);
    assert_eq!(time.as_micros(), 3_456_789);
    assert_eq!(time.as_millis(), 3_456);
    assert_eq!(at(0, 999).as_micros(), 0);
    assert_eq!(at(0, 1_000).as_micros(), 1);
    assert_eq!(at(1, 0).as_micros(), 1_000_000);
    assert_eq!(at(0, 999_999).as_millis(), 0);
    assert_eq!(at(0, 1_000_000).as_millis(), 1);
}

#[test]
fn the_time_in_milliseconds_wraps_around_like_libinput() {
    // 5,000,000 s is 5,000,000,000 ms, which is 705,032,704 past 2^32
    assert_eq!(at(5_000_000, 0).as_millis(), 705_032_704);
}

#[test]
fn times_are_equal_only_when_both_parts_are() {
    assert_eq!(at(1, 2), at(1, 2));
    assert_ne!(at(1, 2), at(1, 3));
    assert_ne!(at(1, 2), at(2, 2));
    assert_ne!(at(1, 2), at(2, 3));
}

#[test]
fn times_are_ordered_by_seconds_and_then_by_nanoseconds() {
    assert_eq!(at(1, 5).cmp(&at(2, 0)), Ordering::Less);
    assert_eq!(at(2, 0).cmp(&at(1, 5)), Ordering::Greater);
    assert_eq!(at(2, 1).cmp(&at(2, 5)), Ordering::Less);
    assert_eq!(at(2, 5).cmp(&at(2, 1)), Ordering::Greater);
    assert_eq!(at(2, 5).cmp(&at(2, 5)), Ordering::Equal);
    assert_eq!(at(1, 9).partial_cmp(&at(2, 0)), Some(Ordering::Less));
    assert_eq!(at(2, 5).partial_cmp(&at(2, 5)), Some(Ordering::Equal));
}

#[test]
fn the_debug_output_shows_the_time() {
    let text = format!("{:?}", at(7, 8));
    assert!(text.contains("Time") && text.contains("tv_sec: 7") && text.contains("tv_nsec: 8"));
}

#[test]
fn the_time_elapsed_between_two_times() {
    assert_eq!(T::elapsed(&at(1, 0), at(3, 500)), Duration::new(2, 500));
    // the nanoseconds of the later time are lower: a second is borrowed
    assert_eq!(T::elapsed(&at(1, 800), at(3, 500)), Duration::new(1, 999_999_700));
    assert_eq!(T::elapsed(&at(5, 5), at(5, 5)), Duration::ZERO);
}

#[test]
fn the_time_elapsed_is_zero_when_the_later_time_is_earlier() {
    assert_eq!(T::elapsed(&at(3, 0), at(1, 0)), Duration::ZERO);
    assert_eq!(T::elapsed(&at(3, 500), at(3, 400)), Duration::ZERO);
    assert_eq!(T::elapsed(&at(3, 500), at(2, 900)), Duration::ZERO);
}

#[test]
fn adding_to_a_time_carries_the_nanoseconds_into_the_seconds() {
    assert_eq!(at(1, 100) + Duration::new(2, 200), at(3, 300));
    assert_eq!(
        at(1, 600_000_000) + Duration::new(2, 700_000_000),
        at(4, 300_000_000)
    );
    assert_eq!(at(1, 999_999_999) + Duration::new(0, 1), at(2, 0));
    assert_eq!(at(1, 5) + at(2, 6), at(3, 11));
    assert_eq!(at(7, 7) + Duration::ZERO, at(7, 7));
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_time_elapsed_after_adding_a_duration_is_that_duration(
        secs in 0..1_000_000_000u64, nanos in 0..1_000_000_000u32,
        add_secs in 0..1_000_000u64, add_nanos in 0..1_000_000_000u32
    ) {
        let start = at(secs, nanos);
        let duration = Duration::new(add_secs, add_nanos);
        let end = start + duration;
        prop_assert_eq!(T::elapsed(&start, end), duration);
        prop_assert!(end >= start);
        prop_assert_eq!(Duration::from(end), Duration::new(secs, nanos) + duration);
    }

    #[test]
    fn the_time_elapsed_never_panics_and_is_zero_in_one_of_the_two_directions(
        a_secs in 0..1_000_000u64, a_nanos in 0..1_000_000_000u32,
        b_secs in 0..1_000_000u64, b_nanos in 0..1_000_000_000u32
    ) {
        let (a, b) = (at(a_secs, a_nanos), at(b_secs, b_nanos));
        prop_assert!(T::elapsed(&a, b) == Duration::ZERO || T::elapsed(&b, a) == Duration::ZERO);
        prop_assert_eq!(T::elapsed(&a, b) > Duration::ZERO, b > a);
    }

    #[test]
    fn the_microseconds_and_milliseconds_are_the_truncated_duration(
        secs in 0..1_000_000_000u64, nanos in 0..1_000_000_000u32
    ) {
        let time = at(secs, nanos);
        let duration = Duration::new(secs, nanos);
        prop_assert_eq!(u128::from(time.as_micros()), duration.as_micros());
        prop_assert_eq!(u128::from(time.as_millis()), duration.as_millis() % (1u128 << 32));
    }
}
