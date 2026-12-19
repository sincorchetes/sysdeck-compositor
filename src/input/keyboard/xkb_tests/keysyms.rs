// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The keysyms of a key, with the modifiers or without, and the latin one that a binding wants

use super::*;

fn shifted(xkb: &Mutex<Xkb>) {
    let mut xkb = xkb.lock().unwrap();
    let shift = 1 << xkb.keymap.mod_get_index(xkb::MOD_NAME_SHIFT);
    xkb.state.update_mask(shift, 0, 0, 0, 0, 0);
}

fn layout(xkb: &Mutex<Xkb>, index: u32) {
    xkb.lock().unwrap().state.update_mask(0, 0, 0, 0, 0, index);
}

#[test]
fn the_modified_sym_follows_the_modifiers() {
    let xkb = Mutex::new(xkb_of("us"));
    let handle = KeysymHandle::new(&xkb, key_a());
    assert_eq!(handle.modified_sym(), Keysym::a);
    assert_eq!(handle.modified_syms(), [Keysym::a]);

    shifted(&xkb);

    assert_eq!(handle.modified_sym(), Keysym::A);
    assert_eq!(handle.modified_syms(), [Keysym::A]);
}

#[test]
fn the_raw_syms_ignore_the_modifiers() {
    let xkb = Mutex::new(xkb_of("us"));
    shifted(&xkb);

    let handle = KeysymHandle::new(&xkb, key_a());

    assert_eq!(handle.raw_syms(), [Keysym::a]);
}

#[test]
fn the_raw_code_is_the_keycode_and_the_handle_prints_it() {
    let xkb = Mutex::new(xkb_of("us"));
    let handle = KeysymHandle::new(&xkb, key_a());

    assert_eq!(handle.raw_code(), key_a());
    assert_eq!(format!("{handle:?}"), format!("{:?}", key_a()));
    assert!(std::ptr::eq(handle.xkb(), &xkb));
}

#[test]
fn a_latin_key_is_its_own_latin_sym() {
    let xkb = Mutex::new(xkb_of("us,ru"));

    let handle = KeysymHandle::new(&xkb, key_a());

    assert_eq!(handle.raw_latin_sym_or_raw_current_sym(), Some(Keysym::a));
}

#[test]
fn a_key_of_a_non_latin_layout_gives_the_latin_sym_of_another_layout() {
    let xkb = Mutex::new(xkb_of("ru,us"));
    layout(&xkb, 0);

    let handle = KeysymHandle::new(&xkb, key_a());

    assert_eq!(handle.raw_syms(), [Keysym::Cyrillic_ef]);
    assert_eq!(handle.raw_latin_sym_or_raw_current_sym(), Some(Keysym::a));
}

#[test]
fn a_key_with_no_latin_layout_to_look_at_keeps_its_own_sym() {
    let xkb = Mutex::new(xkb_of("ru"));

    let handle = KeysymHandle::new(&xkb, key_a());

    assert_eq!(
        handle.raw_latin_sym_or_raw_current_sym(),
        Some(Keysym::Cyrillic_ef)
    );
}

#[test]
fn another_layout_that_is_not_latin_either_does_not_replace_the_sym() {
    let xkb = Mutex::new(xkb_of("ru,gr"));

    let handle = KeysymHandle::new(&xkb, key_a());

    assert_eq!(
        handle.raw_latin_sym_or_raw_current_sym(),
        Some(Keysym::Cyrillic_ef)
    );
}

#[test]
fn a_key_that_gives_no_sym_gives_none() {
    let xkb = Mutex::new(xkb_of("us"));
    let past_the_last = Keycode::new(xkb.lock().unwrap().keymap.max_keycode().raw() + 1);

    let handle = KeysymHandle::new(&xkb, past_the_last);

    assert_eq!(handle.raw_latin_sym_or_raw_current_sym(), None);
}
