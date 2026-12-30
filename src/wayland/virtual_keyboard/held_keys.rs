// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The keys a virtual keyboard holds down, kept so they can be released when it goes away.

use std::ops::RangeInclusive;

use xkbcommon::xkb;

use crate::backend::input::KeyState;

/// The most keys a virtual keyboard may hold down at once (a real keyboard rolls over far fewer)
pub(super) const MAX_HELD_KEYS: usize = 256;

/// `KEY_MAX` of evdev: the last key of a keyboard that uses the keymap of the seat
const EVDEV_KEY_MAX: u32 = 0x2ff;

/// Keycodes of the protocol are those of xkb less this
const XKB_OFFSET: u32 = 8;

#[derive(Debug)]
pub(super) struct HeldKeys {
    /// The keycodes of the protocol that the keymap of the keyboard defines
    known: RangeInclusive<u32>,
    /// Newest last, so they are released in the opposite order
    pressed: Vec<u32>,
}

impl HeldKeys {
    /// Keys of a keyboard that has no keymap yet: none is known
    pub(super) fn new() -> Self {
        Self {
            known: no_keys(),
            pressed: Vec::new(),
        }
    }

    /// Takes the keys `keymap` defines, or those of evdev for the keymap of the seat (`None`)
    pub(super) fn set_keymap(&mut self, keymap: Option<&xkb::Keymap>) {
        self.known = match keymap {
            Some(keymap) => protocol_keys(keymap.min_keycode().raw(), keymap.max_keycode().raw()),
            None => 0..=EVDEV_KEY_MAX,
        };
    }

    /// Whether the event is passed on. A press of a key the keymap does not define, or past the
    /// most keys held, is dropped; so is the release of a key that is neither held nor defined.
    pub(super) fn accept(&mut self, key: u32, state: KeyState) -> bool {
        match state {
            KeyState::Pressed => self.press(key),
            KeyState::Released => self.release(key),
        }
    }

    /// The keys still held, newest last, and none held any more
    pub(super) fn take(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.pressed)
    }

    fn press(&mut self, key: u32) -> bool {
        if self.pressed.contains(&key) {
            return true;
        }
        if !self.known.contains(&key) || self.pressed.len() >= MAX_HELD_KEYS {
            return false;
        }
        self.pressed.push(key);
        true
    }

    fn release(&mut self, key: u32) -> bool {
        let held = self.pressed.len();
        self.pressed.retain(|pressed| *pressed != key);
        self.pressed.len() != held || self.known.contains(&key)
    }
}

/// The keycodes of the protocol for the xkb keycodes `min..=max`
fn protocol_keys(min: u32, max: u32) -> RangeInclusive<u32> {
    match max.checked_sub(XKB_OFFSET) {
        Some(last) => min.saturating_sub(XKB_OFFSET)..=last,
        None => no_keys(),
    }
}

#[allow(clippy::reversed_empty_ranges)]
fn no_keys() -> RangeInclusive<u32> {
    1..=0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held_keys_up_to(last: u32) -> HeldKeys {
        HeldKeys {
            known: 0..=last,
            pressed: Vec::new(),
        }
    }

    #[test]
    fn no_key_is_known_before_a_keymap() {
        let mut keys = HeldKeys::new();
        assert!(!keys.accept(0, KeyState::Pressed));
        assert!(!keys.accept(0, KeyState::Released));
    }

    #[test]
    fn the_keymap_of_the_seat_knows_the_keys_of_evdev() {
        let mut keys = HeldKeys::new();
        keys.set_keymap(None);
        assert!(keys.accept(EVDEV_KEY_MAX, KeyState::Pressed));
        assert!(!keys.accept(EVDEV_KEY_MAX + 1, KeyState::Pressed));
        assert_eq!(keys.take(), [EVDEV_KEY_MAX]);
    }

    #[test]
    fn the_keys_of_a_keymap_are_its_keycodes_less_the_offset_of_xkb() {
        assert_eq!(protocol_keys(8, 255), 0..=247);
        assert_eq!(protocol_keys(9, 9), 1..=1);
        assert_eq!(protocol_keys(0, 8), 0..=0);
        assert!(protocol_keys(0, 7).is_empty());
    }

    #[test]
    fn a_press_past_the_keymap_is_dropped_and_not_held() {
        let mut keys = held_keys_up_to(10);
        assert!(keys.accept(10, KeyState::Pressed));
        assert!(!keys.accept(11, KeyState::Pressed));
        assert!(!keys.accept(u32::MAX, KeyState::Pressed));
        assert_eq!(keys.take(), [10]);
    }

    #[test]
    fn no_more_than_the_most_keys_are_held() {
        let mut keys = held_keys_up_to(u32::MAX);
        for key in 0..MAX_HELD_KEYS as u32 {
            assert!(keys.accept(key, KeyState::Pressed));
        }
        assert!(!keys.accept(MAX_HELD_KEYS as u32, KeyState::Pressed));
        // a key already held repeats even at the most
        assert!(keys.accept(0, KeyState::Pressed));
        assert_eq!(keys.take().len(), MAX_HELD_KEYS);
    }

    #[test]
    fn a_key_pressed_twice_is_held_once_in_the_order_of_its_first_press() {
        let mut keys = held_keys_up_to(100);
        keys.accept(1, KeyState::Pressed);
        keys.accept(2, KeyState::Pressed);
        keys.accept(1, KeyState::Pressed);
        keys.accept(3, KeyState::Pressed);
        assert!(keys.accept(2, KeyState::Released));
        assert_eq!(keys.take(), [1, 3]);
        assert!(keys.take().is_empty());
    }

    #[test]
    fn a_key_held_under_an_old_keymap_can_still_be_released() {
        let mut keys = held_keys_up_to(100);
        keys.accept(50, KeyState::Pressed);
        keys.known = 0..=10;
        assert!(keys.accept(50, KeyState::Released));
        assert!(!keys.accept(50, KeyState::Released));
        assert!(keys.accept(5, KeyState::Released));
    }
}
