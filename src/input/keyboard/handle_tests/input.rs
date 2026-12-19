// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Keys on their way to the client: the focus, the sources and the keys that were held when a surface got it

use wayland_server::{Resource, protocol::wl_surface::WlSurface};

use super::*;

/// The key `Shift`: 42 in evdev
const KEY_SHIFT: u32 = 42 + 8;

fn tap(typing: &mut Typing, source: KeyboardSource, code: u32, state: KeyState) {
    typing.with(|keyboard, data| {
        keyboard.input_from_source::<(), _>(
            source,
            data,
            Keycode::new(code),
            state,
            Serial::from(4),
            InputTime::from_millis(9),
            |_, _, _| FilterResult::Forward,
        );
    });
}

#[test]
fn a_key_reaches_the_focus_and_modifiers_follow_the_key_that_changed_them() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();

    typing.press(KEY_A, 5);
    assert_eq!(typing.events(), vec![(KEY, vec![5, 7, EVDEV_A, 1])]);

    typing.press(KEY_SHIFT, 6);
    let events = typing.events();
    assert_eq!(opcodes(&events), [KEY, MODIFIERS]);
    assert_eq!(events[1].1[1], 1, "shift is depressed");
}

#[test]
fn a_key_held_by_two_sources_is_released_when_the_last_one_lets_go() {
    let mut typing = Typing::new();
    typing.focus();
    let other = KeyboardSource::new_auxiliary();
    tap(&mut typing, KeyboardSource::MAIN, KEY_A, KeyState::Pressed);
    tap(&mut typing, other, KEY_A, KeyState::Pressed);
    typing.events();

    tap(&mut typing, KeyboardSource::MAIN, KEY_A, KeyState::Released);
    assert_eq!(typing.events(), vec![], "the other source still holds it");

    tap(&mut typing, other, KEY_A, KeyState::Released);
    assert_eq!(opcodes(&typing.events()), [KEY]);
}

#[test]
fn releasing_a_source_releases_the_keys_only_it_held() {
    let mut typing = Typing::new();
    typing.focus();
    let other = KeyboardSource::new_auxiliary();
    tap(&mut typing, other, KEY_A, KeyState::Pressed);
    tap(&mut typing, other, KEY_A + 1, KeyState::Pressed);
    tap(&mut typing, KeyboardSource::MAIN, KEY_A + 1, KeyState::Pressed);
    typing.events();

    typing.with(|keyboard, data| keyboard.release_source(data, other));

    let events = typing.events();
    let keys: Vec<_> = events.iter().filter(|(opcode, _)| *opcode == KEY).collect();
    assert_eq!(keys.len(), 1, "only the key that nobody else holds: {events:?}");
    assert_eq!(keys[0].1[2..], [EVDEV_A, 0]);
    assert!(
        typing
            .with(|keyboard, _| keyboard.pressed_keys())
            .contains(&Keycode::new(KEY_A + 1))
    );
}

#[test]
fn a_key_forwarded_with_changed_modifiers_is_followed_by_them() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();

    typing.with(|keyboard, data| {
        keyboard.input_forward(
            data,
            Keycode::new(KEY_A),
            KeyState::Pressed,
            Serial::from(8),
            InputTime::from_millis(1),
            true,
        );
    });

    assert_eq!(opcodes(&typing.events()), [KEY, MODIFIERS]);
}

#[test]
fn a_surface_that_gets_the_focus_is_told_the_keys_and_the_modifiers_that_are_held() {
    let mut typing = Typing::new();
    typing.press(KEY_SHIFT, 1);
    typing.press(KEY_A, 2);

    typing.focus();

    let events = typing.events();
    let enter = events
        .iter()
        .find(|(opcode, _)| *opcode == ENTER)
        .expect("an enter");
    assert!(enter.1.contains(&EVDEV_A), "{enter:?}");
    let modifiers = events
        .iter()
        .find(|(opcode, _)| *opcode == MODIFIERS)
        .expect("modifiers");
    assert_eq!(modifiers.1[1], 1, "shift is depressed");
}

#[test]
fn the_same_focus_twice_is_not_entered_twice() {
    let mut typing = Typing::new();

    typing.focus();
    typing.focus();

    assert_eq!(
        opcodes(&typing.events())
            .iter()
            .filter(|opcode| **opcode == ENTER)
            .count(),
        1
    );
}

#[test]
fn another_surface_takes_the_focus_from_the_first() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();
    let second = typing.client.new_surface();

    typing.client.keyboard_focus(Some(second));

    let events = typing.events();
    assert_eq!(opcodes(&events)[..2], [LEAVE, ENTER], "{events:?}");
    let seen = typing.client.resource::<WlSurface>(second).id().protocol_id();
    assert!(events[1].1.contains(&seen));
}
