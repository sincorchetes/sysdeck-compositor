// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The xkb state of a keyboard, its modifiers, layouts, LEDs and keysyms, over real keymaps

use super::*;

mod context;
mod keysyms;
mod leds;
mod modifiers;
mod state;

/// The code of the key `A`: 30 in evdev, and 8 more in a keymap
pub(super) fn key_a() -> Keycode {
    Keycode::new(38)
}

pub(super) fn keymap_of(layouts: &str) -> xkb::Keymap {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    xkb::Keymap::new_from_names(&context, "", "", layouts, "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
        .expect("the keymaps of xkeyboard-config are installed")
}

pub(super) fn xkb_of(layouts: &str) -> Xkb {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = keymap_of(layouts);
    let state = xkb::State::new(&keymap);
    Xkb {
        context,
        keymap,
        state,
    }
}
