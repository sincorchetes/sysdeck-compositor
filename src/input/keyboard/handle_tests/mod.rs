// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The keyboard handle of a seat, driven by the compositor while a client reads its `wl_keyboard`

use super::*;
use crate::wayland::{
    fuzz::{FuzzState, client::FuzzClient},
    wire::events_in,
};

mod grab;
mod input;
mod keymap;
mod state;

const GET_KEYBOARD: u16 = 1;

// the events of a `wl_keyboard`
const KEYMAP: u16 = 0;
const ENTER: u16 = 1;
const LEAVE: u16 = 2;
const KEY: u16 = 3;
const MODIFIERS: u16 = 4;
const REPEAT_INFO: u16 = 5;

/// The code of the key `A` in the keymap
const KEY_A: u32 = 38;
/// What a client reads as the key `A`
const EVDEV_A: u32 = 30;

type Events = Vec<(u16, Vec<u32>)>;

/// A client with a `wl_keyboard` and a surface, on the seat of the fuzzer
pub(super) struct Typing {
    pub(super) client: FuzzClient,
    pub(super) keyboard: u32,
    pub(super) surface: u32,
}

impl Typing {
    pub(super) fn new() -> Self {
        Self::at(7)
    }

    /// The client bound `wl_seat` at `version`
    pub(super) fn at(version: u32) -> Self {
        let mut client = FuzzClient::new();
        let seat = client.bind_global_at("wl_seat", version);
        let keyboard = client.make(seat, GET_KEYBOARD, &[], &[]);
        let surface = client.new_surface();
        client.messages();
        Self {
            client,
            keyboard,
            surface,
        }
    }

    /// What the `wl_keyboard` got since the last call
    pub(super) fn events(&mut self) -> Events {
        events_in(&self.client.messages(), self.keyboard)
    }

    pub(super) fn focus(&mut self) {
        self.client.keyboard_focus(Some(self.surface));
    }

    pub(super) fn press(&mut self, code: u32, serial: u32) {
        self.client.press_key(code, true, serial);
    }

    pub(super) fn release(&mut self, code: u32, serial: u32) {
        self.client.press_key(code, false, serial);
    }

    pub(super) fn with<T>(&mut self, f: impl FnOnce(&KeyboardHandle<FuzzState>, &mut FuzzState) -> T) -> T {
        self.client.with_keyboard(f)
    }
}

/// The opcodes of the events, without their arguments
pub(super) fn opcodes(events: &Events) -> Vec<u16> {
    events.iter().map(|(opcode, _)| *opcode).collect()
}
