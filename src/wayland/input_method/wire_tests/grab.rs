// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The keyboard grab of the input method

use super::*;

const GRAB_KEYMAP: u16 = 0;
const GRAB_KEY: u16 = 1;
const GRAB_MODIFIERS: u16 = 2;
const GRAB_REPEAT_INFO: u16 = 3;
const GRAB_RELEASE: u16 = 0;
const GET_KEYBOARD: u16 = 1;
const KEYBOARD_ENTER: u16 = 1;
const KEYBOARD_KEY: u16 = 3;
/// The code of the key `A` of the keymap, 30 in evdev
const KEY_A: u32 = 38;
const LEFT_SHIFT: u32 = 50;

impl Composing {
    fn grab(&mut self) -> u32 {
        self.grab_with(self.input_method)
    }

    fn grab_with(&mut self, input_method: u32) -> u32 {
        let grab = self.client.make(input_method, IM_GRAB_KEYBOARD, &[], &[]);
        self.client.messages();
        grab
    }

    /// The opcodes of the events of each object since the last call, in one read
    fn heard<const N: usize>(&mut self, objects: [u32; N]) -> [Vec<u16>; N] {
        let wire = self.client.messages();
        objects.map(|object| {
            events_in(&wire, object)
                .iter()
                .map(|(opcode, _)| *opcode)
                .collect()
        })
    }
}

#[test]
fn grabbing_the_keyboard_sends_the_repeat_the_keymap_and_the_modifiers() {
    let mut composing = Composing::new();

    let grab = composing
        .client
        .make(composing.input_method, IM_GRAB_KEYBOARD, &[], &[]);

    let events = composing.events(grab);
    let opcodes: Vec<u16> = events.iter().map(|(opcode, _)| *opcode).collect();
    assert_eq!(opcodes, [GRAB_REPEAT_INFO, GRAB_KEYMAP, GRAB_MODIFIERS]);
    assert_eq!(events[0].1.len(), 2);
    assert!(events[0].1[0] > 0, "the rate of the repeat");
    assert!(composing.client.input_method().keyboard_grabbed());
    assert_eq!(
        composing
            .client
            .input_method()
            .keyboard_grab_client()
            .map(|c| c.id()),
        Some(composing.client.server_client().id())
    );
}

#[test]
fn a_key_goes_to_the_grab_and_not_to_the_client_with_the_focus() {
    let mut composing = Composing::new();
    let keyboard = composing.client.make(composing.seat, GET_KEYBOARD, &[], &[]);
    composing.client.keyboard_focus(Some(composing.surface));
    let grab = composing.grab();
    composing.client.messages();

    composing.client.press_key(KEY_A, true, 5);

    let wire = composing.client.messages();
    assert_eq!(events_in(&wire, grab), vec![(GRAB_KEY, vec![5, 7, 30, 1])]);
    assert_eq!(events_in(&wire, keyboard), vec![]);
}

#[test]
fn the_key_carries_the_serial_of_the_active_text_input_when_there_is_one() {
    let mut composing = Composing::new();
    let grab = composing.grab();
    composing.activate();
    composing.client.messages();

    composing.client.press_key(KEY_A, true, 5);
    composing.client.press_key(KEY_A, false, 6);

    assert_eq!(
        composing.events(grab),
        vec![(GRAB_KEY, vec![1, 7, 30, 1]), (GRAB_KEY, vec![1, 7, 30, 0])]
    );
}

#[test]
fn a_modifier_is_sent_after_the_key_that_changed_it() {
    let mut composing = Composing::new();
    let grab = composing.grab();

    composing.client.press_key(LEFT_SHIFT, true, 5);

    let events = composing.events(grab);
    assert_eq!(
        events.iter().map(|(opcode, _)| *opcode).collect::<Vec<_>>(),
        [GRAB_KEY, GRAB_MODIFIERS]
    );
    assert_eq!(events[1].1[0], 5);
    assert_ne!(events[1].1[1], 0, "shift is depressed");
}

#[test]
fn releasing_the_grab_gives_the_keyboard_back() {
    let mut composing = Composing::new();
    let keyboard = composing.client.make(composing.seat, GET_KEYBOARD, &[], &[]);
    composing.client.keyboard_focus(Some(composing.surface));
    let grab = composing.grab();

    composing.client.send(grab, GRAB_RELEASE, &[]);
    composing.client.messages();
    assert!(!composing.client.input_method().keyboard_grabbed());
    assert!(composing.client.input_method().keyboard_grab_client().is_none());

    composing.client.press_key(KEY_A, true, 5);
    let [on_grab, on_keyboard] = composing.heard([grab, keyboard]);
    assert!(on_grab.is_empty());
    assert!(on_keyboard.contains(&KEYBOARD_KEY), "{on_keyboard:?}");
}

#[test]
fn an_input_method_that_is_not_the_active_one_cannot_take_the_keyboard_or_give_it_back() {
    let mut composing = Composing::new();
    let grab = composing.grab();
    let second = composing.another_input_method();
    composing.client.messages();

    let inert = composing.grab_with(second);
    composing.client.press_key(KEY_A, true, 5);
    let [on_inert, on_grab] = composing.heard([inert, grab]);
    assert!(on_inert.is_empty());
    assert_eq!(on_grab, [GRAB_KEY]);

    composing.client.send(inert, GRAB_RELEASE, &[]);
    composing.client.messages();
    assert!(composing.client.input_method().keyboard_grabbed());
    composing.client.press_key(KEY_A, false, 6);
    assert_eq!(composing.heard([grab]), [[GRAB_KEY]]);
}

#[test]
fn an_input_method_that_leaves_takes_its_grab_with_it() {
    let mut composing = Composing::new();
    let keyboard = composing.client.make(composing.seat, GET_KEYBOARD, &[], &[]);
    composing.client.keyboard_focus(Some(composing.surface));
    let grab = composing.grab();
    composing.client.messages();

    composing.client.send(composing.input_method, IM_DESTROY, &[]);
    composing.client.messages();
    composing.client.press_key(KEY_A, true, 5);

    let [on_grab, on_keyboard] = composing.heard([grab, keyboard]);
    assert!(on_grab.is_empty());
    assert!(on_keyboard.contains(&KEYBOARD_KEY), "{on_keyboard:?}");
}

#[test]
fn a_grab_left_behind_by_an_input_method_that_left_holds_nothing() {
    let mut composing = Composing::new();
    let old = composing.grab();
    composing.client.send(composing.input_method, IM_DESTROY, &[]);
    let next = composing.another_input_method();
    composing.client.messages();
    let new = composing.grab_with(next);

    composing.client.send(old, GRAB_RELEASE, &[]);
    composing.client.messages();

    assert!(composing.client.input_method().keyboard_grabbed());
    composing.client.press_key(KEY_A, true, 5);
    assert_eq!(composing.heard([new, old]), [vec![GRAB_KEY], vec![]]);
}

#[test]
fn the_focus_changes_while_the_keyboard_is_grabbed() {
    let mut composing = Composing::new();
    let keyboard = composing.client.make(composing.seat, GET_KEYBOARD, &[], &[]);
    composing.grab();
    composing.client.messages();

    composing.client.keyboard_focus(Some(composing.surface));

    assert!(composing.heard([keyboard])[0].contains(&KEYBOARD_ENTER));
}
