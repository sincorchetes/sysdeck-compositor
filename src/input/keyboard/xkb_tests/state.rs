// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What an `Xkb` says about its keymap and its layouts

use super::*;

#[test]
fn the_keymap_is_given_as_the_text_clients_get() {
    let xkb = xkb_of("us");

    let text = xkb.keymap_as_string();

    assert!(text.starts_with("xkb_keymap"), "{text}");
    assert!(text.contains("xkb_symbols"));
}

#[test]
fn the_active_layout_follows_the_locked_group() {
    let mut xkb = xkb_of("us,de");
    assert_eq!(xkb.active_layout(), Layout(0));

    xkb.state.update_mask(0, 0, 0, 0, 0, 1);

    assert_eq!(xkb.active_layout(), Layout(1));
}

#[test]
fn each_layout_has_a_name_of_its_own() {
    let xkb = xkb_of("us,de");

    assert!(xkb.layout_name(Layout(0)).contains("English"));
    assert!(xkb.layout_name(Layout(1)).contains("German"));
}

#[test]
fn the_layouts_are_all_those_of_the_keymap_in_order() {
    let xkb = xkb_of("us,ru,de");

    assert_eq!(
        xkb.layouts().collect::<Vec<_>>(),
        [Layout(0), Layout(1), Layout(2)]
    );
}

#[test]
fn the_raw_syms_of_a_key_are_those_of_the_layout_asked_at_level_zero() {
    let xkb = xkb_of("us,ru");

    assert_eq!(xkb.raw_syms_for_key_in_layout(key_a(), Layout(0)), [Keysym::a]);
    assert_eq!(
        xkb.raw_syms_for_key_in_layout(key_a(), Layout(1)),
        [Keysym::Cyrillic_ef]
    );
}

#[test]
fn an_xkb_can_be_printed() {
    let text = format!("{:?}", xkb_of("us"));

    assert!(text.starts_with("Xkb"), "{text}");
}
