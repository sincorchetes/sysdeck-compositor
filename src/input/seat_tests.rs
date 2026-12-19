// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The seat: its name, its weak references and how it is compared and printed

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use super::*;
use crate::wayland::fuzz::client::FuzzClient;

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn a_seat_has_the_name_it_was_made_with() {
    let client = FuzzClient::new();

    assert_eq!(client.seat().name(), "seat0");
}

#[test]
fn a_weak_seat_lives_as_long_as_the_seat_does() {
    let weak = {
        let client = FuzzClient::new();
        let weak = client.seat().downgrade();
        assert!(weak.is_alive());
        assert!(weak.upgrade().is_some());
        weak
    };

    assert!(!weak.is_alive());
    assert!(weak.upgrade().is_none());
}

#[test]
fn a_seat_is_equal_to_its_clone_and_hashes_apart_from_another_seat() {
    let (first, second) = (FuzzClient::new(), FuzzClient::new());
    let (seat, other) = (first.seat(), second.seat());

    assert_eq!(seat, seat.clone());
    assert_ne!(seat, other);
    assert_eq!(hash_of(&seat), hash_of(&seat.clone()));
    assert_ne!(hash_of(&seat), hash_of(&other));
}

#[test]
fn the_seat_and_the_state_of_the_seats_can_be_printed() {
    let mut client = FuzzClient::new();

    let seat = format!("{:?}", client.seat());
    let state = client.with_keyboard(|_, data| format!("{:?}", data.seat_state()));

    assert!(seat.starts_with("Seat"), "{seat}");
    assert!(seat.contains("SeatRc"), "{seat}");
    assert!(seat.contains("known_seats"), "{seat}");
    assert!(state.starts_with("SeatState"), "{state}");
    assert!(state.contains("seats"), "{state}");
}
