// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Helpers for keyboard targets and key codes.

use super::*;

pub(crate) fn for_each_focused_kbds<D: SeatHandler + 'static>(
    seat: &Seat<D>,
    surface: &WlSurface,
    mut f: impl FnMut(WlKeyboard),
) {
    if let Some(keyboard) = seat.get_keyboard() {
        let inner = keyboard.arc.known_kbds.lock().unwrap();
        for kbd in &*inner {
            let Ok(kbd) = kbd.upgrade() else {
                continue;
            };

            if kbd.id().same_client_as(&surface.id()) {
                f(kbd.clone())
            }
        }
    }
}

/// Serialize keycodes for the `WlKeyboard` interface
pub fn serialize_pressed_keys(keys: impl Iterator<Item = Keycode>) -> Vec<u8> {
    keys.filter_map(evdev_code).flat_map(u32::to_ne_bytes).collect()
}

/// The evdev code of an xkb keycode, which the `wl_keyboard` events carry; `None` for a keycode
/// below 8, which has no evdev code (and must not make the subtraction wrap).
pub(crate) fn evdev_code(key: Keycode) -> Option<u32> {
    key.raw().checked_sub(8)
}

#[cfg(test)]
mod evdev_tests {
    use super::{Keycode, evdev_code, serialize_pressed_keys};

    #[test]
    fn an_xkb_keycode_is_the_evdev_code_plus_eight() {
        assert_eq!(evdev_code(Keycode::new(8)), Some(0));
        assert_eq!(evdev_code(Keycode::new(38)), Some(30));
    }

    #[test]
    fn a_keycode_below_eight_has_no_evdev_code() {
        assert_eq!(evdev_code(Keycode::new(7)), None);
        assert_eq!(evdev_code(Keycode::new(0)), None);
    }

    #[test]
    fn pressed_keys_without_an_evdev_code_are_left_out() {
        let keys = [Keycode::new(3), Keycode::new(9)].into_iter();
        assert_eq!(serialize_pressed_keys(keys), 1u32.to_ne_bytes().to_vec());
    }
}
