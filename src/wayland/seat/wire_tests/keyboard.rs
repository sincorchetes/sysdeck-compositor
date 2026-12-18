// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_keyboard`: focus, keys and modifiers as the client is told

use super::*;

const ENTER: u16 = 1;
const LEAVE: u16 = 2;
const KEY: u16 = 3;
const MODIFIERS: u16 = 4;
const PRESSED: u32 = 1;
const RELEASED: u32 = 0;
/// The code of the keymap of a letter key, and of the left shift
const LETTER: u32 = 38;
const SHIFT: u32 = 50;
/// What the client is told: the code of the keymap minus eight
const EVDEV_OFFSET: u32 = 8;
const SHIFT_MASK: u32 = 1;

/// A client with a keyboard and a surface
fn typing() -> (Desk, u32, u32) {
    let mut desk = Desk::new();
    let keyboard = desk.keyboard();
    let surface = desk.surface();
    desk.client.messages();
    (desk, keyboard, surface)
}

#[test]
fn the_keyboard_focus_enters_and_leaves_the_surface() {
    let (mut desk, keyboard, surface) = typing();

    desk.client.keyboard_focus(Some(surface));
    assert_eq!(
        desk.events(keyboard),
        vec![(ENTER, vec![1, surface, 0]), (MODIFIERS, vec![1, 0, 0, 0, 0])]
    );

    desk.client.keyboard_focus(None);
    assert_eq!(desk.events(keyboard), vec![(LEAVE, vec![1, surface])]);
}

#[test]
fn the_focus_moves_from_a_surface_to_another() {
    let (mut desk, keyboard, first) = typing();
    let second = desk.surface();
    desk.client.keyboard_focus(Some(first));
    desk.client.messages();

    desk.client.keyboard_focus(Some(second));

    let events = desk.events(keyboard);
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].0, LEAVE);
    assert_eq!(events[1], (ENTER, vec![1, second, 0]));
    assert_eq!(events[2].0, MODIFIERS);
}

#[test]
fn keys_are_told_to_the_keyboard_of_the_focus_with_the_code_of_the_device() {
    let (mut desk, keyboard, surface) = typing();
    desk.client.keyboard_focus(Some(surface));
    desk.client.messages();

    desk.client.press_key(LETTER, true, 40);
    desk.client.press_key(LETTER, false, 41);

    assert_eq!(
        desk.events(keyboard),
        vec![
            (KEY, vec![40, 7, LETTER - EVDEV_OFFSET, PRESSED]),
            (KEY, vec![41, 7, LETTER - EVDEV_OFFSET, RELEASED]),
        ]
    );
}

#[test]
fn a_key_without_a_focus_is_told_to_nobody() {
    let (mut desk, keyboard, _) = typing();

    desk.client.press_key(LETTER, true, 40);

    assert_eq!(desk.events(keyboard), vec![]);
}

#[test]
fn a_modifier_is_told_with_the_key_that_changes_it() {
    let (mut desk, keyboard, surface) = typing();
    desk.client.keyboard_focus(Some(surface));
    desk.client.messages();

    desk.client.press_key(SHIFT, true, 40);

    let events = desk.events(keyboard);
    assert!(events.contains(&(KEY, vec![40, 7, SHIFT - EVDEV_OFFSET, PRESSED])));
    let modifiers = events
        .iter()
        .find(|(opcode, _)| *opcode == MODIFIERS)
        .expect("modifiers");
    assert_eq!(modifiers.1[1], SHIFT_MASK);
}

#[test]
fn a_keyboard_made_while_a_surface_has_the_focus_is_told_of_it_with_the_modifiers() {
    let (mut desk, _, surface) = typing();
    desk.client.keyboard_focus(Some(surface));
    desk.client.press_key(SHIFT, true, 40);
    desk.client.messages();

    let late = desk.keyboard();

    let events = desk.events(late);
    assert_eq!(events.len(), 4);
    assert_eq!(events[2], (ENTER, vec![1, surface, 4, SHIFT - EVDEV_OFFSET]));
    assert_eq!(events[3].0, MODIFIERS);
    assert_eq!(events[3].1[1], SHIFT_MASK);
}

#[test]
fn a_surface_that_is_destroyed_while_it_has_the_focus_makes_the_keyboard_leave_it() {
    let (mut desk, keyboard, surface) = typing();
    desk.client.keyboard_focus(Some(surface));
    desk.client.messages();

    desk.client.send(surface, 0, &[]);

    assert_eq!(desk.events(keyboard), vec![(LEAVE, vec![1, surface])]);
}

#[test]
fn a_surface_that_lost_the_focus_leaves_no_hook_behind() {
    let (mut desk, keyboard, surface) = typing();
    desk.client.keyboard_focus(Some(surface));
    desk.client.keyboard_focus(None);
    desk.client.messages();

    desk.client.send(surface, 0, &[]);

    assert_eq!(desk.events(keyboard), vec![]);
}

#[test]
fn a_surface_that_gets_the_focus_again_does_not_leave_twice_when_destroyed() {
    let (mut desk, keyboard, surface) = typing();
    desk.client.keyboard_focus(Some(surface));
    desk.client.keyboard_focus(None);
    desk.client.keyboard_focus(Some(surface));
    desk.client.messages();

    desk.client.send(surface, 0, &[]);

    assert_eq!(desk.events(keyboard).len(), 1);
}

#[test]
fn a_released_keyboard_is_told_nothing_more() {
    let (mut desk, keyboard, surface) = typing();
    desk.client.send(keyboard, KEYBOARD_RELEASE, &[]);
    desk.client.messages();

    desk.client.keyboard_focus(Some(surface));

    assert_eq!(desk.events(keyboard), vec![]);
    assert_eq!(desk.client.keyboards_of_client(keyboard), (false, 0));
}

#[test]
fn the_keyboard_api_finds_the_keyboards_of_a_client() {
    let (mut desk, keyboard, _) = typing();
    desk.client.messages();

    assert_eq!(desk.client.keyboards_of_client(keyboard), (true, 1));
}
