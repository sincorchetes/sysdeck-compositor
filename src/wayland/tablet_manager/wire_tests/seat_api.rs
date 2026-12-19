// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The tablet seat, its tablets and tools as the compositor holds them: counting, clearing and comparing

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use super::*;
use crate::{
    backend::input::{TabletToolCapabilities, TabletToolDescriptor, TabletToolType},
    input::tablet::tool::TabletToolHandle,
    wayland::fuzz::FuzzState,
};

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn eraser() -> TabletToolDescriptor {
    TabletToolDescriptor {
        tool_type: TabletToolType::Eraser,
        hardware_serial: 1,
        hardware_id_wacom: 2,
        capabilities: TabletToolCapabilities::PRESSURE,
    }
}

#[test]
fn clearing_the_tablets_leaves_none() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&tablet());
    assert_eq!(desk.client.tablet_counts().0, 1);

    desk.client.tablet_seat().clear_tablets();

    assert_eq!(desk.client.tablet_counts().0, 0);
}

#[test]
fn the_tools_of_a_seat_are_given_by_their_description_and_clearing_them_leaves_none() {
    let mut desk = Desk::new();
    desk.client.add_tool(&pen());
    desk.client.add_tool(&eraser());

    let tools = desk.client.tablet_seat().get_tools();
    assert_eq!(tools.len(), 2);
    assert!(tools.contains_key(&pen()));
    assert!(tools.contains_key(&eraser()));

    desk.client.tablet_seat().clear_tools();

    assert_eq!(desk.client.tablet_counts().1, 0);
    assert!(desk.client.tablet_seat().get_tools().is_empty());
}

#[test]
fn a_tablet_is_equal_to_itself_hashes_apart_and_can_be_printed() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&tablet());
    let other_descriptor = TabletDescriptor {
        name: "Other".to_string(),
        ..tablet()
    };
    desk.client.add_tablet(&other_descriptor);
    let seat = desk.client.tablet_seat();
    let (first, second) = (
        seat.get_tablet(&tablet()).unwrap(),
        seat.get_tablet(&other_descriptor).unwrap(),
    );

    assert_eq!(first, first.clone());
    assert_ne!(first, second);
    assert_eq!(hash_of(&first), hash_of(&first.clone()));
    assert_ne!(hash_of(&first), hash_of(&second));
    let text = format!("{first:?}");
    assert!(text.starts_with("Tablet"), "{text}");
    assert!(text.contains("TabletRc"), "{text}");
    assert!(text.contains("wp_tablet"), "{text}");
}

#[test]
fn a_weak_tablet_lives_as_long_as_the_tablet_does() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&tablet());
    let weak = desk
        .client
        .tablet_seat()
        .get_tablet(&tablet())
        .unwrap()
        .downgrade();
    assert!(weak.is_alive());
    assert!(weak.upgrade().is_some());

    desk.client.remove_tablet(&tablet());
    drop(desk);

    assert!(!weak.is_alive());
    assert!(weak.upgrade().is_none());
}

#[test]
fn a_tablet_seat_is_equal_to_itself_hashes_apart_and_can_be_printed() {
    let (first, second) = (Desk::new(), Desk::new());
    let (seat, other) = (first.client.tablet_seat(), second.client.tablet_seat());

    assert_eq!(seat, seat.clone());
    assert_ne!(seat, other);
    assert_eq!(hash_of(&seat), hash_of(&seat.clone()));
    assert_ne!(hash_of(&seat), hash_of(&other));
    let text = format!("{seat:?}");
    assert!(text.starts_with("TabletSeat"), "{text}");
    assert!(text.contains("tablets"), "{text}");
    assert!(text.contains("tools"), "{text}");
}

#[test]
fn a_weak_tablet_seat_lives_as_long_as_the_seat_does() {
    let weak = {
        let desk = Desk::new();
        let weak = desk.client.tablet_seat().downgrade();
        assert!(weak.is_alive());
        assert!(weak.upgrade().is_some());
        weak
    };

    assert!(!weak.is_alive());
    assert!(weak.upgrade().is_none());
}

#[test]
fn a_tool_handle_is_equal_to_itself_hashes_apart_and_can_be_printed() {
    let mut desk = Desk::new();
    desk.client.add_tool(&pen());
    desk.client.add_tool(&eraser());
    let seat = desk.client.tablet_seat();
    let (first, second): (TabletToolHandle<FuzzState>, TabletToolHandle<FuzzState>) =
        (seat.get_tool(&pen()).unwrap(), seat.get_tool(&eraser()).unwrap());

    assert_eq!(first, first.clone());
    assert_ne!(first, second);
    assert_eq!(hash_of(&first), hash_of(&first.clone()));
    assert_ne!(hash_of(&first), hash_of(&second));
    let text = format!("{first:?}");
    assert!(text.starts_with("TabletToolHandle"), "{text}");
    assert!(text.contains("TabletToolRc"), "{text}");
    assert!(text.contains("descriptor"), "{text}");
    assert!(text.contains("focus"), "{text}");
}

#[test]
fn a_weak_tool_handle_lives_as_long_as_the_tool_does() {
    let mut desk = Desk::new();
    desk.client.add_tool(&pen());
    let weak = desk.client.tablet_seat().get_tool(&pen()).unwrap().downgrade();
    assert!(weak.is_alive());
    assert!(weak.upgrade().is_some());

    desk.client.remove_tool(&pen());
    drop(desk);

    assert!(!weak.is_alive());
    assert!(weak.upgrade().is_none());
}
