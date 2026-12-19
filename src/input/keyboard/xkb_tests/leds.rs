// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The LEDs of a keyboard as the state of its modifiers lights them

use super::*;

fn caps_locked(state: &mut xkb::State) {
    let caps = state.get_keymap().mod_get_index(xkb::MOD_NAME_CAPS);
    state.update_mask(0, 0, 1 << caps, 0, 0, 0);
}

#[test]
fn a_keymap_maps_the_leds_it_has() {
    let mapping = LedMapping::from_keymap(&keymap_of("us"));

    assert!(mapping.num.is_some());
    assert!(mapping.caps.is_some());
    assert!(mapping.scroll.is_some());
    assert_ne!(mapping.num, mapping.caps);
}

#[test]
fn a_led_that_changed_is_reported_once() {
    let keymap = keymap_of("us");
    let mapping = LedMapping::from_keymap(&keymap);
    let mut state = xkb::State::new(&keymap);
    let mut leds = LedState::default();

    assert!(
        leds.update_with(&state, &mapping),
        "from unknown to off is a change"
    );
    assert!(!leds.update_with(&state, &mapping));
    caps_locked(&mut state);
    assert!(leds.update_with(&state, &mapping));
    assert_eq!(leds.caps, Some(true));
    assert!(!leds.update_with(&state, &mapping));
}

#[test]
fn the_leds_of_a_state_are_read_from_it() {
    let keymap = keymap_of("us");
    let mapping = LedMapping::from_keymap(&keymap);
    let mut state = xkb::State::new(&keymap);
    caps_locked(&mut state);

    let leds = LedState::from_state(&state, &mapping);

    assert_eq!(leds.caps, Some(true));
    assert_eq!(leds.scroll, Some(false));
}
