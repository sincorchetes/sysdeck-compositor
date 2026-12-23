// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The touch handle of a seat, driven by the compositor while a client reads its `wl_touch`

use super::*;
use crate::wayland::{
    fuzz::{FuzzState, client::FuzzClient},
    wire::events_in,
};

mod events;
mod grab;
mod internal;

const GET_TOUCH: u16 = 2;

// the events of a `wl_touch`
const DOWN: u16 = 0;
const UP: u16 = 1;
const MOTION: u16 = 2;
const FRAME: u16 = 3;
const CANCEL: u16 = 4;
const SHAPE: u16 = 5;
const ORIENTATION: u16 = 6;

pub(super) type Events = Vec<(u16, Vec<u32>)>;

/// A client with a `wl_touch` and a surface
pub(super) struct Touching {
    pub(super) client: FuzzClient,
    pub(super) touch: u32,
    pub(super) surface: u32,
}

impl Touching {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let seat = client.objects_of("wl_seat")[0];
        let touch = client.make(seat, GET_TOUCH, &[], &[]);
        let surface = client.new_surface();
        client.messages();
        Self {
            client,
            touch,
            surface,
        }
    }

    /// What the `wl_touch` got since the last call
    pub(super) fn events(&mut self) -> Events {
        events_in(&self.client.messages(), self.touch)
    }

    pub(super) fn with<T>(&mut self, f: impl FnOnce(&TouchHandle<FuzzState>, &mut FuzzState) -> T) -> T {
        self.client.with_touch(f)
    }
}

/// The opcodes of the events, without their arguments
pub(super) fn opcodes(events: &Events) -> Vec<u16> {
    events.iter().map(|(opcode, _)| *opcode).collect()
}
