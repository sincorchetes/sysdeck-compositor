// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The `wl_seat` global: what a client is told when it binds, and what it may ask for

use super::*;
use crate::wayland::wire::string_of;

const CAPABILITIES: u16 = 0;
const NAME: u16 = 1;
const POINTER: u32 = 1;
const KEYBOARD: u32 = 2;
const TOUCH: u32 = 4;
const MISSING_CAPABILITY: u32 = 0;
const POINTER_CAPABILITY: u32 = 0;
const KEYBOARD_CAPABILITY: u32 = 1;
const TOUCH_CAPABILITY: u32 = 2;
const KEYMAP: u16 = 0;
const REPEAT_INFO: u16 = 5;

#[test]
fn binding_tells_the_name_and_then_the_capabilities() {
    let mut desk = Desk::new();
    let seat = desk.client.bind_global_at("wl_seat", 10);

    let events = desk.events(seat);

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].0, NAME);
    assert_eq!(string_of(&events[0].1), "seat0");
    assert_eq!(events[1], (CAPABILITIES, vec![POINTER | KEYBOARD | TOUCH]));
}

#[test]
fn a_seat_of_version_one_has_no_name() {
    let mut desk = Desk::new();
    let seat = desk.client.bind_global_at("wl_seat", 1);

    let events = desk.events(seat);

    assert_eq!(events, vec![(CAPABILITIES, vec![POINTER | KEYBOARD | TOUCH])]);
}

#[test]
fn a_seat_of_version_two_has_its_name() {
    let mut desk = Desk::new();
    let seat = desk.client.bind_global_at("wl_seat", 2);

    let events = desk.events(seat);

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].0, NAME);
}

#[test]
fn a_keyboard_gets_its_keymap_and_how_keys_repeat() {
    let mut desk = Desk::new();
    let keyboard = desk.keyboard();

    let events = desk.events(keyboard);

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].0, KEYMAP);
    assert_eq!(events[1], (REPEAT_INFO, vec![25, 200]));
}

#[test]
fn a_keyboard_of_version_three_is_not_told_how_keys_repeat() {
    let (mut desk, _) = Desk::at_version(3);
    let keyboard = desk.keyboard();

    let events = desk.events(keyboard);

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, KEYMAP);
}

#[test]
fn a_seat_that_lost_a_capability_refuses_to_make_it() {
    for (which, opcode, name) in [
        (POINTER_CAPABILITY, GET_POINTER, "pointer"),
        (KEYBOARD_CAPABILITY, GET_KEYBOARD, "keyboard"),
        (TOUCH_CAPABILITY, GET_TOUCH, "touch"),
    ] {
        let mut desk = Desk::new();
        desk.client.change_capability(which, false);
        let seat = desk.client.bind_global_at("wl_seat", 10);
        desk.client.messages();

        desk.client.make(seat, opcode, &[], &[]);

        assert_eq!(
            desk.client.protocol_error(),
            Some((seat, MISSING_CAPABILITY)),
            "{name}"
        );
    }
}

#[test]
fn a_seat_that_had_a_capability_when_it_was_bound_may_still_ask_for_it() {
    for (which, opcode) in [
        (POINTER_CAPABILITY, GET_POINTER),
        (KEYBOARD_CAPABILITY, GET_KEYBOARD),
        (TOUCH_CAPABILITY, GET_TOUCH),
    ] {
        let mut desk = Desk::new();
        let seat = desk.seat();
        desk.client.change_capability(which, false);
        desk.client.messages();

        desk.client.make(seat, opcode, &[], &[]);

        assert_eq!(desk.client.protocol_error(), None, "{which}");
    }
}

#[test]
fn a_capability_that_comes_back_is_announced() {
    let mut desk = Desk::new();
    let seat = desk.seat();
    desk.client.change_capability(TOUCH_CAPABILITY, false);
    desk.client.messages();

    desk.client.change_capability(TOUCH_CAPABILITY, true);

    assert_eq!(
        desk.events(seat),
        vec![(CAPABILITIES, vec![POINTER | KEYBOARD | TOUCH])]
    );
}

#[test]
fn a_seat_that_is_released_is_gone() {
    let mut desk = Desk::new();
    let seat = desk.seat();

    desk.client.send(seat, SEAT_RELEASE, &[]);
    desk.client.messages();

    assert_eq!(desk.client.protocol_error(), None);
    assert!(desk.client.objects_of("wl_seat").is_empty());
    assert!(!desk.client.seat_owns_a_resource());
}

#[test]
fn the_seat_knows_the_resources_of_a_client() {
    let mut desk = Desk::new();

    assert!(desk.client.seat_owns_a_resource());
    assert_eq!(desk.client.seat_resources_of_client(), 1);
    assert!(desk.client.seat_has_global());

    desk.client.bind_global_at("wl_seat", 10);
    desk.client.messages();
    assert_eq!(desk.client.seat_resources_of_client(), 2);
}
