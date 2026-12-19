// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a keyboard handle says of its keys, modifiers, LEDs, focus and repeat

use super::*;

fn shift() -> ModifiersState {
    ModifiersState {
        shift: true,
        ..Default::default()
    }
}

#[test]
fn the_pressed_keys_are_those_that_went_down_and_not_up() {
    let mut typing = Typing::new();
    assert!(typing.with(|keyboard, _| keyboard.pressed_keys()).is_empty());

    typing.press(KEY_A, 1);
    assert_eq!(
        typing.with(|keyboard, _| keyboard.pressed_keys()),
        HashSet::from([Keycode::new(KEY_A)])
    );

    typing.release(KEY_A, 2);
    assert!(typing.with(|keyboard, _| keyboard.pressed_keys()).is_empty());
}

#[test]
fn the_keysyms_of_the_pressed_keys_are_given_to_a_callback() {
    let mut typing = Typing::new();
    typing.press(KEY_A, 1);

    let syms = typing.with(|keyboard, _| {
        keyboard.with_pressed_keysyms(|keys| keys.iter().map(KeysymHandle::modified_sym).collect::<Vec<_>>())
    });

    assert_eq!(syms, [Keysym::a]);
}

#[test]
fn a_keysym_is_found_on_the_key_that_makes_it_at_any_level() {
    let mut typing = Typing::new();

    let (lower, upper, none) = typing.with(|keyboard, _| {
        (
            keyboard.keycode_for_keysym(Keysym::a),
            keyboard.keycode_for_keysym(Keysym::A),
            keyboard.keycode_for_keysym(Keysym::Cyrillic_ef),
        )
    });

    assert_eq!(lower, Some(Keycode::new(KEY_A)));
    assert_eq!(upper, Some(Keycode::new(KEY_A)));
    assert_eq!(none, None);
}

#[test]
fn setting_the_modifiers_changes_them_once() {
    let mut typing = Typing::new();

    let first = typing.with(|keyboard, _| keyboard.set_modifier_state(shift()));
    let state = typing.with(|keyboard, _| keyboard.modifier_state());
    let second = typing.with(|keyboard, _| keyboard.set_modifier_state(shift()));

    assert_eq!(first, xkb::STATE_MODS_DEPRESSED | xkb::STATE_MODS_EFFECTIVE);
    assert!(state.shift);
    assert_eq!(state.serialized.depressed, 1);
    assert_eq!(second, 0, "nothing changed");
}

#[test]
fn a_lock_that_is_set_lights_its_led_and_tells_the_compositor() {
    let mut typing = Typing::new();
    assert_eq!(typing.with(|keyboard, _| keyboard.led_state().caps), Some(false));

    typing.with(|keyboard, _| {
        keyboard.set_modifier_state(ModifiersState {
            caps_lock: true,
            ..Default::default()
        })
    });

    assert_eq!(typing.with(|keyboard, _| keyboard.led_state().caps), Some(true));
}

#[test]
fn a_key_that_lights_a_led_tells_the_compositor_once() {
    let mut typing = Typing::new();
    // 58 in evdev, and 8 more in a keymap
    let caps_lock = 58 + 8;

    typing.press(caps_lock, 1);
    typing.release(caps_lock, 2);

    let leds = typing.client.led_changes();
    assert_eq!(leds.len(), 1, "{leds:?}");
    assert_eq!(leds[0].caps, Some(true));
}

#[test]
fn the_modifiers_are_sent_to_the_focus_when_the_compositor_advertises_them() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();

    typing.with(|keyboard, _| keyboard.set_modifier_state(shift()));
    assert_eq!(typing.events(), vec![], "setting them tells no client");
    typing.with(|keyboard, state| keyboard.advertise_modifier_state(state));

    let events = typing.events();
    assert_eq!(opcodes(&events), [MODIFIERS]);
    assert_eq!(events[0].1[1], 1, "the depressed modifiers");
}

#[test]
fn nothing_is_advertised_when_nothing_has_the_focus() {
    let mut typing = Typing::new();
    typing.with(|keyboard, _| keyboard.set_modifier_state(shift()));

    typing.with(|keyboard, state| keyboard.advertise_modifier_state(state));

    assert_eq!(typing.events(), vec![]);
}

#[test]
fn a_keyboard_is_focused_from_the_focus_to_the_loss_of_it() {
    let mut typing = Typing::new();
    assert!(!typing.with(|keyboard, _| keyboard.is_focused()));
    assert_eq!(typing.with(|keyboard, _| keyboard.current_focus()), None);

    typing.focus();
    assert!(typing.with(|keyboard, _| keyboard.is_focused()));
    let focus = typing.with(|keyboard, _| keyboard.current_focus());
    assert_eq!(
        focus.map(|surface| wayland_server::Resource::id(&surface).protocol_id()),
        Some(typing.surface)
    );

    typing.client.keyboard_focus(None);
    assert!(!typing.with(|keyboard, _| keyboard.is_focused()));
}

#[test]
fn the_serial_of_the_last_enter_is_kept_while_the_focus_lasts() {
    let mut typing = Typing::new();
    assert_eq!(typing.with(|keyboard, _| keyboard.last_enter()), None);

    typing.focus();
    assert_eq!(
        typing.with(|keyboard, _| keyboard.last_enter()),
        Some(Serial::from(1))
    );

    typing.client.keyboard_focus(None);
    assert_eq!(typing.with(|keyboard, _| keyboard.last_enter()), None);
}

#[test]
fn the_repeat_info_is_the_rate_and_the_delay_it_was_made_with() {
    let mut typing = Typing::new();

    assert_eq!(typing.with(|keyboard, _| keyboard.repeat_info()), (25, 200));
}

#[test]
fn changing_the_repeat_info_tells_a_keyboard_that_knows_it() {
    let mut typing = Typing::new();
    typing.events();

    typing.with(|keyboard, _| keyboard.change_repeat_info(40, 500));

    assert_eq!(typing.with(|keyboard, _| keyboard.repeat_info()), (40, 500));
    assert_eq!(typing.events(), vec![(REPEAT_INFO, vec![40, 500])]);
}

#[test]
fn changing_the_repeat_info_does_not_tell_a_keyboard_of_a_version_that_lacks_it() {
    let mut typing = Typing::at(3);
    typing.events();

    typing.with(|keyboard, _| keyboard.change_repeat_info(40, 500));

    assert_eq!(typing.events(), vec![]);
}

#[test]
fn a_keyboard_of_version_4_is_the_first_to_be_told_the_repeat_info() {
    let mut typing = Typing::at(4);

    typing.with(|keyboard, _| keyboard.change_repeat_info(10, 20));

    assert_eq!(typing.events(), vec![(REPEAT_INFO, vec![10, 20])]);
}

#[test]
fn the_keyboard_and_its_parts_can_be_printed() {
    let mut typing = Typing::new();

    let text = typing.with(|keyboard, _| format!("{keyboard:?}"));

    assert!(text.starts_with("KeyboardHandle"), "{text}");
    assert!(text.contains("KbdRc"), "{text}");
    assert!(text.contains("KbdInternal"), "{text}");
}
