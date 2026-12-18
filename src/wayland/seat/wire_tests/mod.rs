// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_seat`, `wl_pointer`, `wl_keyboard` and `wl_touch` through a fake client: what the compositor does
//! with the input and what the client is told

use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

mod axis;
mod keyboard;
mod pointer;
mod seat_requests;
mod touch;

// the opcodes of the requests of wl_seat
const GET_POINTER: u16 = 0;
const GET_KEYBOARD: u16 = 1;
const GET_TOUCH: u16 = 2;
const SEAT_RELEASE: u16 = 3;
const RELEASE: u16 = 1;
const KEYBOARD_RELEASE: u16 = 0;
const TOUCH_RELEASE: u16 = 0;

/// The number a position is on the wire: a fixed point with 8 bits of fraction
pub(super) fn fixed(value: u32) -> u32 {
    value * 256
}

/// A client with a seat that has a pointer, a keyboard and touch
pub(super) struct Desk {
    pub(super) client: FuzzClient,
}

impl Desk {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        client.messages();
        Self { client }
    }

    /// A client whose seat is bound at this version, so are its pointer, keyboard and touch
    pub(super) fn at_version(version: u32) -> (Self, u32) {
        let mut desk = Self::new();
        let seat = desk.client.bind_global_at("wl_seat", version);
        desk.client.messages();
        (desk, seat)
    }

    pub(super) fn seat(&self) -> u32 {
        *self.client.objects_of("wl_seat").last().expect("a wl_seat")
    }

    pub(super) fn pointer(&mut self) -> u32 {
        let seat = self.seat();
        self.client.make(seat, GET_POINTER, &[], &[])
    }

    pub(super) fn keyboard(&mut self) -> u32 {
        let seat = self.seat();
        self.client.make(seat, GET_KEYBOARD, &[], &[])
    }

    pub(super) fn touch(&mut self) -> u32 {
        let seat = self.seat();
        self.client.make(seat, GET_TOUCH, &[], &[])
    }

    pub(super) fn surface(&mut self) -> u32 {
        self.client.new_surface()
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }
}
