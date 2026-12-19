// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Changing the keymap of a keyboard that clients read, and the text a compositor injects

use super::{super::xkb_tests::keymap_of, *};

/// The name of the first layout of the keyboard
fn first_layout(typing: &mut Typing) -> String {
    typing.with(|keyboard, data| {
        keyboard.with_xkb_state(data, |context| {
            context.xkb().lock().unwrap().layout_name(Layout(0)).to_owned()
        })
    })
}

fn german_text() -> String {
    keymap_of("de").get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
}

fn count(events: &Events, wanted: u16) -> usize {
    events.iter().filter(|(opcode, _)| *opcode == wanted).count()
}

#[test]
fn a_keymap_in_text_replaces_the_one_of_the_keyboard_and_clients_are_sent_it() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();

    let result = typing.with(|keyboard, data| keyboard.set_keymap_from_string(data, german_text()));

    assert!(result.is_ok());
    assert!(first_layout(&mut typing).contains("German"));
    let events = typing.events();
    assert_eq!(count(&events, KEYMAP), 1, "{events:?}");
    assert_eq!(
        count(&events, MODIFIERS),
        1,
        "the focus is told the modifiers again"
    );
}

#[test]
fn a_keymap_in_text_that_is_not_one_is_refused_and_changes_nothing() {
    let mut typing = Typing::new();
    let before = first_layout(&mut typing);

    let result = typing.with(|keyboard, data| keyboard.set_keymap_from_string(data, "not a keymap".into()));

    assert!(matches!(result, Err(Error::BadKeymap)));
    assert_eq!(first_layout(&mut typing), before);
}

#[test]
fn a_configuration_replaces_the_keymap_and_one_that_does_not_exist_is_refused() {
    let mut typing = Typing::new();

    let german = typing.with(|keyboard, data| {
        keyboard.set_xkb_config(
            data,
            XkbConfig {
                layout: "de",
                ..Default::default()
            },
        )
    });
    assert!(german.is_ok());
    assert!(first_layout(&mut typing).contains("German"));

    let missing = typing.with(|keyboard, data| {
        keyboard.set_xkb_config(
            data,
            XkbConfig {
                layout: "no-such-layout",
                ..Default::default()
            },
        )
    });
    assert!(matches!(missing, Err(Error::BadKeymap)));
    assert!(
        first_layout(&mut typing).contains("German"),
        "the old keymap stays"
    );
}

#[test]
fn a_keymap_file_replaces_the_keymap_and_the_same_file_twice_is_sent_once() {
    let mut typing = Typing::new();
    typing.events();
    let file = KeymapFile::new(&keymap_of("de"));

    let first = typing.with(|keyboard, data| keyboard.set_keymap_from_keymap_file(data, file.clone()));
    let second = typing.with(|keyboard, data| keyboard.set_keymap_from_keymap_file(data, file.clone()));

    assert!(first.is_ok() && second.is_ok());
    assert!(first_layout(&mut typing).contains("German"));
    assert_eq!(count(&typing.events(), KEYMAP), 1);
    assert_eq!(typing.with(|keyboard, _| keyboard.keymap_file().id()), file.id());
}

#[test]
fn a_keymap_file_gives_a_file_with_its_text_and_a_zero_after_it() {
    let file = KeymapFile::new(&keymap_of("us"));
    let text = file.as_str().to_owned();
    assert!(text.starts_with("xkb_keymap"), "{text}");

    let mut read = Vec::new();
    file.with_fd(false, |fd, size| {
        let mut buffer = vec![0xffu8; size];
        let got = rustix::io::pread(fd, &mut buffer, 0).unwrap();
        buffer.truncate(got);
        read = buffer;
        assert_eq!(size, text.len() + 1);
    })
    .unwrap();

    assert_eq!(read.last(), Some(&0));
    assert_eq!(&read[..text.len()], text.as_bytes());
}

#[test]
fn the_same_keyboard_is_equal_to_itself_and_not_to_another() {
    let mut typing = Typing::new();
    let other = KeyboardHandle::<FuzzState>::new(XkbConfig::default(), 200, 25, xkb::CONTEXT_NO_FLAGS)
        .expect("a keyboard");

    let (same, different) = typing.with(|keyboard, _| (*keyboard == keyboard.clone(), *keyboard == other));

    assert!(same);
    assert!(!different);
}

#[test]
fn the_keys_and_the_locks_that_are_held_survive_a_change_of_keymap() {
    let mut typing = Typing::new();
    typing.press(KEY_SHIFT_CODE, 1);
    typing.with(|keyboard, _| {
        let mut mods = keyboard.modifier_state();
        mods.caps_lock = true;
        keyboard.set_modifier_state(mods)
    });

    typing
        .with(|keyboard, data| keyboard.set_keymap_from_string(data, german_text()))
        .unwrap();

    let mods = typing.with(|keyboard, _| keyboard.modifier_state());
    assert!(mods.shift, "the key is still down");
    assert!(mods.caps_lock, "the lock stays");
}

/// The key `Shift`: 42 in evdev
const KEY_SHIFT_CODE: u32 = 42 + 8;

#[test]
fn text_is_typed_into_the_focus_with_a_keymap_of_its_own_and_the_seat_keymap_comes_back() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();

    typing.with(|keyboard, data| {
        keyboard.inject_text_keysyms(data, &[Keysym::a, Keysym::b], InputTime::from_millis(3))
    });

    let events = typing.events();
    assert_eq!(
        opcodes(&events),
        [KEYMAP, MODIFIERS, KEY, KEY, KEY, KEY, KEYMAP, MODIFIERS],
        "{events:?}"
    );
    let keys: Vec<_> = events.iter().filter(|(opcode, _)| *opcode == KEY).collect();
    let typed: Vec<_> = keys.iter().map(|(_, words)| (words[2], words[3])).collect();
    assert_eq!(typed, [(1, 1), (1, 0), (2, 1), (2, 0)]);
}

#[test]
fn a_keysym_without_a_name_is_skipped_and_the_rest_are_typed() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();

    typing.with(|keyboard, data| {
        keyboard.inject_text_keysyms(
            data,
            &[Keysym::a, Keysym::NoSymbol, Keysym::b],
            InputTime::from_millis(3),
        )
    });

    assert_eq!(count(&typing.events(), KEY), 4);
}

#[test]
fn nothing_is_injected_without_a_focus_or_without_anything_to_type() {
    let mut typing = Typing::new();

    typing.with(|keyboard, data| keyboard.inject_text_keysyms(data, &[Keysym::a], InputTime::from_millis(3)));
    typing.focus();
    typing.events();
    typing.with(|keyboard, data| {
        keyboard.inject_text_keysyms(data, &[Keysym::NoSymbol], InputTime::from_millis(3))
    });
    typing.with(|keyboard, data| keyboard.inject_text_keysyms(data, &[], InputTime::from_millis(3)));

    assert_eq!(typing.events(), vec![]);
}

#[test]
fn only_as_many_keysyms_as_there_are_spare_keycodes_are_typed() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();
    let many = vec![Keysym::a; 300];

    typing.with(|keyboard, data| keyboard.inject_text_keysyms(data, &many, InputTime::from_millis(3)));

    // the keycodes 9 to 255, a press and a release each
    assert_eq!(count(&typing.events(), KEY), 247 * 2);
}

#[test]
fn the_modifiers_held_when_text_is_injected_come_back_after_it() {
    let mut typing = Typing::new();
    typing.press(KEY_SHIFT_CODE, 1);
    typing.focus();
    typing.events();

    typing.with(|keyboard, data| keyboard.inject_text_keysyms(data, &[Keysym::a], InputTime::from_millis(3)));

    let events = typing.events();
    let modifiers: Vec<_> = events.iter().filter(|(opcode, _)| *opcode == MODIFIERS).collect();
    assert_eq!(modifiers.len(), 2);
    assert_eq!(modifiers[0].1[1], 0, "none while the text is typed");
    assert_eq!(modifiers[1].1[1], 1, "shift again after it");
}
