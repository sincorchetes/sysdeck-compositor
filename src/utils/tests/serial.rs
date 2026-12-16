// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::cmp::Ordering;

use proptest::prelude::*;

use crate::utils::{SERIAL_COUNTER, Serial, SerialCounter};

/// The distance from which a serial is taken to have wrapped around
const HALF: u32 = u32::MAX / 2;

#[test]
fn a_new_counter_starts_at_one_and_counts_up() {
    let counter = SerialCounter::new();
    assert_eq!(u32::from(counter.next_serial()), 1);
    assert_eq!(u32::from(counter.next_serial()), 2);
    assert_eq!(u32::from(counter.next_serial()), 3);
    assert_eq!(u32::from(SerialCounter::default().next_serial()), 1);
}

#[test]
fn the_global_counter_gives_ever_newer_serials() {
    let first = SERIAL_COUNTER.next_serial();
    let second = SERIAL_COUNTER.next_serial();
    assert_ne!(first, second);
    assert!(second.is_no_older_than(&first));
}

#[test]
fn a_serial_converts_to_and_from_its_number() {
    assert_eq!(u32::from(Serial::from(0)), 0);
    assert_eq!(u32::from(Serial::from(7)), 7);
    assert_eq!(u32::from(Serial::from(u32::MAX)), u32::MAX);
    assert_eq!(Serial::from(7), Serial::from(7));
    assert_ne!(Serial::from(7), Serial::from(8));
}

#[test]
fn the_comparison_flips_when_the_distance_is_half_the_range_or_more() {
    let zero = Serial::from(0);

    // just below half the range: the plain order
    assert_eq!(zero.partial_cmp(&Serial::from(HALF - 1)), Some(Ordering::Less));
    // at half the range: the counter has wrapped around, the order flips
    assert_eq!(zero.partial_cmp(&Serial::from(HALF)), Some(Ordering::Greater));
    assert_eq!(Serial::from(HALF).partial_cmp(&zero), Some(Ordering::Less));
    assert_eq!(zero.partial_cmp(&Serial::from(u32::MAX)), Some(Ordering::Greater));
}

#[test]
fn a_serial_is_no_older_than_itself_and_than_the_ones_before_it() {
    let serial = Serial::from(100);
    assert!(serial.is_no_older_than(&serial));
    assert!(serial.is_no_older_than(&Serial::from(99)));
    assert!(!serial.is_no_older_than(&Serial::from(101)));
}

#[test]
fn a_serial_after_the_wrap_around_is_newer_than_one_before_it() {
    let before = Serial::from(u32::MAX - 1);
    let after = Serial::from(2);
    assert!(after.is_no_older_than(&before));
    assert!(!before.is_no_older_than(&after));
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_serial_a_short_way_ahead_is_newer_even_across_the_wrap_around(
        start in any::<u32>(), step in 1..HALF
    ) {
        let older = Serial::from(start);
        let newer = Serial::from(start.wrapping_add(step));
        prop_assert!(older < newer);
        prop_assert!(newer > older);
        prop_assert!(newer.is_no_older_than(&older));
        prop_assert!(!older.is_no_older_than(&newer));
    }

    #[test]
    fn a_serial_is_equal_to_itself_in_every_comparison(value in any::<u32>()) {
        let serial = Serial::from(value);
        prop_assert_eq!(serial.partial_cmp(&serial), Some(Ordering::Equal));
        prop_assert!(serial.is_no_older_than(&serial));
    }

    #[test]
    fn the_comparison_of_two_serials_is_antisymmetric(a in any::<u32>(), b in any::<u32>()) {
        let (a, b) = (Serial::from(a), Serial::from(b));
        prop_assert_eq!(a.partial_cmp(&b), b.partial_cmp(&a).map(Ordering::reverse));
    }
}
