// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_virtual_keyboard_v1` through a fake client

mod keys;

use std::collections::HashSet;

use wayland_server::Resource;

use super::tests::{a_keymap_text, file_with};
use crate::{
    backend::input::{Device, DeviceCapability},
    wayland::fuzz::{KeyboardSeen, client::FuzzClient},
};

const CREATE_VIRTUAL_KEYBOARD: u16 = 0;
const KEYMAP: u16 = 0;
const KEY: u16 = 1;
const NO_KEYMAP_ERROR: u32 = 0;
const XKB_V1: u32 = 1;
const NO_KEYMAP: u32 = 0;

struct Typist {
    client: FuzzClient,
    manager: u32,
    seat: u32,
}

impl Typist {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("zwp_virtual_keyboard_manager_v1")[0];
        let seat = client.objects_of("wl_seat")[0];
        client.messages();
        Self {
            client,
            manager,
            seat,
        }
    }

    fn keyboard(&mut self) -> u32 {
        let keyboard = self
            .client
            .make(self.manager, CREATE_VIRTUAL_KEYBOARD, &[self.seat], &[]);
        self.client.messages();
        keyboard
    }

    fn keymap(&mut self, keyboard: u32, format: u32, text: &[u8], size: u32) {
        self.client
            .send_with_fds(keyboard, KEYMAP, &[format, size], &[file_with(text)]);
    }

    /// A keyboard that sent a keymap of its own
    fn keyboard_with_keymap(&mut self) -> u32 {
        let keyboard = self.keyboard();
        let text = a_keymap_text();
        self.keymap(keyboard, XKB_V1, text.as_bytes(), text.len() as u32);
        keyboard
    }

    fn key(&mut self, keyboard: u32, time: u32, key: u32, state: u32) {
        self.client.send(keyboard, KEY, &[time, key, state]);
    }

    /// What the compositor was told, one line for each event
    fn log(&mut self) -> Vec<String> {
        self.client.messages();
        self.client
            .keyboard_events()
            .iter()
            .map(|seen| match seen {
                KeyboardSeen::Added(_) => "added".into(),
                KeyboardSeen::Removed(_) => "removed".into(),
                KeyboardSeen::KeymapChanged(_) => "keymap".into(),
                KeyboardSeen::Key {
                    time,
                    key,
                    count,
                    state,
                    ..
                } => format!("key {key} {state:?} at {time} x{count}"),
                KeyboardSeen::Modifiers { masks, .. } => format!("modifiers {masks:?}"),
            })
            .collect()
    }
}

#[test]
fn a_keyboard_is_a_device_only_after_its_first_keymap() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard();
    assert!(typist.log().is_empty());

    let text = a_keymap_text();
    typist.keymap(keyboard, XKB_V1, text.as_bytes(), text.len() as u32);
    assert_eq!(typist.log(), ["added"]);
    assert!(typist.client.protocol_error().is_none());
}

#[test]
fn a_second_keymap_changes_the_keymap_of_the_device_it_does_not_add_another() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    let text = a_keymap_text();
    typist.keymap(keyboard, XKB_V1, text.as_bytes(), text.len() as u32);
    assert_eq!(typist.log(), ["added", "keymap"]);
}

#[test]
fn the_device_knows_its_seat_its_keymap_and_what_it_is() {
    let mut typist = Typist::new();
    typist.keyboard_with_keymap();
    typist.log();
    let [KeyboardSeen::Added(device)] = typist.client.keyboard_events() else {
        panic!("one device was added");
    };

    assert_eq!(device.wl_seat().id().protocol_id(), typist.seat);
    assert!(device.keymap().is_some());
    assert!(device.client().is_some());
    assert_eq!(device.name(), "virtual keyboard");
    assert!(device.id().starts_with("virtual-keyboard-"));
    assert!(device.has_capability(DeviceCapability::Keyboard));
    assert!(!device.has_capability(DeviceCapability::Pointer));
    assert!(!device.has_capability(DeviceCapability::Touch));
    assert_eq!(device.usb_id(), None);
    assert_eq!(device.syspath(), None);
}

#[test]
fn a_keyboard_without_a_keymap_of_its_own_uses_the_one_of_the_seat() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard();
    typist.keymap(keyboard, NO_KEYMAP, b"", 0);
    assert_eq!(typist.log(), ["added"]);
    let [KeyboardSeen::Added(device)] = typist.client.keyboard_events() else {
        panic!("one device was added");
    };
    assert!(device.keymap().is_none());
    assert!(typist.client.protocol_error().is_none());
}

// `VirtualKeyboardDevice` has an atomic inside, but its `Hash` and `Eq` look only at its Wayland object, which
// does not change: the key cannot move in the set.
#[allow(clippy::mutable_key_type)]
#[test]
fn keyboards_are_told_apart_by_their_object_and_their_source() {
    let mut typist = Typist::new();
    let first = typist.keyboard_with_keymap();
    typist.keyboard_with_keymap();
    typist.key(first, 1, 30, 1);
    typist.log();
    let [
        KeyboardSeen::Added(one),
        KeyboardSeen::Added(two),
        KeyboardSeen::Key { device: again, .. },
    ] = typist.client.keyboard_events()
    else {
        panic!("two devices and a key");
    };

    assert_eq!(one, again);
    assert_ne!(one, two);
    assert_ne!(one.source(), two.source());
    assert_eq!(one.source(), again.source());
    let set: HashSet<_> = [one.clone(), two.clone(), again.clone()].into_iter().collect();
    assert_eq!(set.len(), 2);
}

#[test]
fn keymaps_the_compositor_cannot_use_leave_the_keyboard_without_a_device() {
    let huge = (1u32 << 20) + 1;
    let cases: [(u32, &[u8], u32); 5] = [
        (XKB_V1, b"not a keymap", 12),
        (XKB_V1, b"", 0),
        (XKB_V1, b"xkb_keymap {};", huge),
        (XKB_V1, b"short", 500),
        (XKB_V1, &[0xff, 0xfe, 0xfd], 3),
    ];
    for (format, text, size) in cases {
        let mut typist = Typist::new();
        let keyboard = typist.keyboard();
        typist.keymap(keyboard, format, text, size);
        assert!(typist.log().is_empty(), "{text:?} {size}");
        typist.key(keyboard, 0, 1, 1);
        assert_eq!(
            typist.client.protocol_error(),
            Some((keyboard, NO_KEYMAP_ERROR)),
            "{text:?} {size}"
        );
    }
}

#[test]
fn a_format_nobody_defined_is_ignored_without_an_error() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard();
    typist.keymap(keyboard, 7, b"", 0);
    assert!(typist.log().is_empty());
    assert!(typist.client.protocol_error().is_none());
}

#[test]
fn a_bad_keymap_does_not_take_away_the_one_that_worked() {
    let mut typist = Typist::new();
    let keyboard = typist.keyboard_with_keymap();
    typist.keymap(keyboard, XKB_V1, b"not a keymap", 12);
    typist.key(keyboard, 0, 1, 1);
    assert_eq!(typist.log(), ["added", "key 9 Pressed at 0 x1"]);
    assert!(typist.client.protocol_error().is_none());
}
