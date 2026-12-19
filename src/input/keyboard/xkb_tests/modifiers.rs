// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The modifiers as the bits a client is sent, and the groups of layouts a state keeps

use super::*;

fn bit_of(state: &xkb::State, name: &str) -> u32 {
    let index = state.get_keymap().mod_get_index(name);
    assert_ne!(index, xkb::MOD_INVALID, "the keymap has the modifier {name}");
    1 << index
}

/// The bits a state with only this modifier on is serialized to: (depressed, locked)
fn serialized_with(change: impl FnOnce(&mut ModifiersState)) -> SerializedMods {
    let state = xkb::State::new(&keymap_of("us"));
    let mut mods = ModifiersState::default();
    change(&mut mods);
    mods.serialize_back(&state)
}

#[test]
fn the_modifiers_that_are_held_are_depressed_and_the_locks_are_locked() {
    let state = xkb::State::new(&keymap_of("us"));
    let held: [(&str, fn(&mut ModifiersState)); 6] = [
        (xkb::MOD_NAME_CTRL, |mods| mods.ctrl = true),
        (xkb::MOD_NAME_ALT, |mods| mods.alt = true),
        (xkb::MOD_NAME_SHIFT, |mods| mods.shift = true),
        (xkb::MOD_NAME_LOGO, |mods| mods.logo = true),
        (xkb::MOD_NAME_ISO_LEVEL3_SHIFT, |mods| {
            mods.iso_level3_shift = true
        }),
        (xkb::MOD_NAME_MOD3, |mods| mods.iso_level5_shift = true),
    ];
    for (name, set) in held {
        let serialized = serialized_with(set);
        assert_eq!(serialized.depressed, bit_of(&state, name), "{name}");
        assert_eq!((serialized.latched, serialized.locked), (0, 0), "{name}");
    }

    let locks: [(&str, fn(&mut ModifiersState)); 2] = [
        (xkb::MOD_NAME_CAPS, |mods| mods.caps_lock = true),
        (xkb::MOD_NAME_NUM, |mods| mods.num_lock = true),
    ];
    for (name, set) in locks {
        let serialized = serialized_with(set);
        assert_eq!(serialized.locked, bit_of(&state, name), "{name}");
        assert_eq!((serialized.depressed, serialized.latched), (0, 0), "{name}");
    }
}

#[test]
fn several_modifiers_serialize_to_the_bits_of_each() {
    let state = xkb::State::new(&keymap_of("us"));

    let serialized = serialized_with(|mods| {
        mods.shift = true;
        mods.ctrl = true;
        mods.caps_lock = true;
    });

    assert_eq!(
        serialized.depressed,
        bit_of(&state, xkb::MOD_NAME_SHIFT) | bit_of(&state, xkb::MOD_NAME_CTRL)
    );
    assert_eq!(serialized.locked, bit_of(&state, xkb::MOD_NAME_CAPS));
}

#[test]
fn the_layout_of_the_state_goes_with_the_serialized_modifiers() {
    let mut state = xkb::State::new(&keymap_of("us,de"));
    state.update_mask(0, 0, 0, 0, 0, 1);

    let serialized = ModifiersState::default().serialize_back(&state);

    assert_eq!(serialized.layout_effective, 1);
}

#[test]
fn a_state_without_groups_has_them_all_at_zero() {
    let state = xkb::State::new(&keymap_of("us,de"));

    assert_eq!(layout_groups(&state), (0, 0, 0));
}

#[test]
fn each_group_is_read_from_its_own_part_of_the_state() {
    let mut state = xkb::State::new(&keymap_of("us,de,ru"));
    state.update_mask(0, 0, 0, 1, 0, 0);
    assert_eq!(layout_groups(&state), (1, 0, 0));

    state.update_mask(0, 0, 0, 0, 2, 0);
    assert_eq!(layout_groups(&state), (0, 2, 0));
}
