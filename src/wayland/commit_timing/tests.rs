// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the wire timestamp conversion.

use super::timestamp_from_wire;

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
