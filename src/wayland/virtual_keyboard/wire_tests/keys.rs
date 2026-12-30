// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_virtual_keyboard_v1` through a fake client

use super::{KEY, NO_KEYMAP, NO_KEYMAP_ERROR, Typist};
use crate::wayland::fuzz::KeyboardSeen;
use crate::wayland::virtual_keyboard::MAX_HELD_KEYS;

const MODIFIERS: u16 = 2;
const DESTROY: u16 = 3;

#[test]
fn keys_and_modifiers_before_a_keymap_are_an_error() {
    for opcode in [KEY, MODIFIERS] {
        let mut typist = Typist::new();
        let keyboard = typist.keyboard();
        let words: &[u32] = if opcode == KEY { &[0, 1, 1] } else { &[1, 2, 3, 4] };
        typist.client.send(keyboard, opcode, words);
        assert_eq!(
            typist.client.protocol_error(),
            Some((keyboard, NO_KEYMAP_ERROR)),
            "{opcode}"
        );
        assert!(typist.client.keyboard_events().is_empty());
    }
}

#[test]
fn a_key_reaches_the_compositor_with_the_offset_of_xkb() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    typist.key(keyboard, 1000, 30, 1);
    typist.key(keyboard, 1050, 30, 0);
    assert_eq!(
        typist.log(),
        ["added", "key 38 Pressed at 1000 x1", "key 38 Released at 1050 x1"]
    );
}

#[test]
fn any_state_but_released_is_a_press() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    typist.key(keyboard, 1, 5, 2);
    typist.key(keyboard, 2, 5, 77);
    typist.key(keyboard, 3, 5, 0);
    assert_eq!(
        typist.log(),
        [
            "added",
            "key 13 Pressed at 1 x1",
            "key 13 Pressed at 2 x1",
            "key 13 Released at 3 x1"
        ]
    );
}

#[test]
fn keys_past_the_keymap_are_dropped_without_an_error() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    for key in [10_000, u32::MAX] {
        typist.key(keyboard, 0, key, 1);
        typist.key(keyboard, 1, key, 0);
    }
    typist.client.send(keyboard, DESTROY, &[]);
    assert_eq!(typist.log(), ["added", "removed"]);
    assert!(typist.client.protocol_error().is_none());
}

#[test]
fn keys_past_the_keys_of_evdev_are_dropped_with_the_keymap_of_the_seat() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard();
    typist.keymap(keyboard, NO_KEYMAP, b"", 0);
    typist.key(keyboard, 0, 0x300, 1);
    typist.key(keyboard, 1, 0x2ff, 1);
    assert_eq!(typist.log(), ["added", "key 775 Pressed at 1 x1"]);
}

#[test]
fn a_keyboard_holds_no_more_than_the_most_keys_and_releases_only_those() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard();
    typist.keymap(keyboard, NO_KEYMAP, b"", 0);
    for key in 0..=MAX_HELD_KEYS as u32 {
        typist.key(keyboard, 0, key, 1);
    }
    typist.client.send(keyboard, DESTROY, &[]);
    let log = typist.log();

    let presses = log
        .iter()
        .filter(|line| line.ends_with("Pressed at 0 x1"))
        .count();
    let releases = log.iter().filter(|line| line.contains("Released")).count();
    assert_eq!((presses, releases), (MAX_HELD_KEYS, MAX_HELD_KEYS));
    let last_held = format!("key {} Released at ", MAX_HELD_KEYS - 1 + 8);
    assert!(log[MAX_HELD_KEYS + 1].starts_with(&last_held), "{log:?}");
}

#[test]
fn modifiers_reach_the_compositor_as_they_were_sent() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    typist.client.send(keyboard, MODIFIERS, &[1, 2, 4, 8]);
    assert_eq!(typist.log(), ["added", "modifiers [1, 2, 4, 8]"]);
}

#[test]
fn destroying_a_keyboard_releases_what_it_held_newest_first_and_removes_it() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    typist.key(keyboard, 1, 10, 1);
    typist.key(keyboard, 2, 20, 1);
    typist.key(keyboard, 3, 20, 1);
    typist.key(keyboard, 4, 30, 1);
    typist.key(keyboard, 5, 10, 0);
    typist.client.send(keyboard, DESTROY, &[]);
    let log = typist.log();

    assert_eq!(log.len(), 9, "{log:?}");
    assert_eq!(log[5], "key 18 Released at 5 x1");
    assert!(log[6].starts_with("key 38 Released at "), "{log:?}");
    assert!(log[7].starts_with("key 28 Released at "), "{log:?}");
    assert_eq!(log[8], "removed");
}

#[test]
fn a_keyboard_that_never_got_a_keymap_leaves_without_a_trace() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard();
    typist.client.send(keyboard, DESTROY, &[]);
    assert!(typist.log().is_empty());
    assert!(typist.client.protocol_error().is_none());
}

#[test]
fn a_client_that_leaves_with_keys_down_releases_them() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    typist.key(keyboard, 1, 10, 1);
    typist.log();
    typist.client.disconnect();
    let log = typist.log();
    assert_eq!(log.len(), 4, "{log:?}");
    assert_eq!(log[1], "key 18 Pressed at 1 x1");
    assert!(log[2].starts_with("key 18 Released at "), "{log:?}");
    assert_eq!(log[3], "removed");
}

#[test]
fn every_event_names_the_device_it_is_about() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    typist.key(keyboard, 1, 10, 1);
    typist.client.send(keyboard, MODIFIERS, &[1, 0, 0, 0]);
    typist.client.send(keyboard, DESTROY, &[]);
    typist.log();

    let events = typist.client.keyboard_events();
    assert_eq!(events.len(), 5);
    assert!(matches!(events[2], KeyboardSeen::Modifiers { .. }));
    assert!(events.iter().all(|seen| seen.device() == events[0].device()));
}
