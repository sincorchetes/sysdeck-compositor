// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_output` and `zxdg_output_v1` through a fake client

use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

mod outputs;
mod xdg_outputs;

/// A client with the output the fuzzer offers
pub(super) struct Screen {
    pub(super) client: FuzzClient,
}

impl Screen {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        client.messages();
        Self { client }
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }
}

// the opcodes of the events of wl_output
pub(super) const GEOMETRY: u16 = 0;
pub(super) const MODE: u16 = 1;
pub(super) const DONE: u16 = 2;
pub(super) const SCALE: u16 = 3;
pub(super) const NAME: u16 = 4;
pub(super) const DESCRIPTION: u16 = 5;
pub(super) const RELEASE: u16 = 0;
pub(super) const CURRENT: u32 = 1;
pub(super) const GET_XDG_OUTPUT: u16 = 1;

/// The number a position is on the wire: a fixed point with 8 bits of fraction
pub(super) fn opcodes(events: &[(u16, Vec<u32>)]) -> Vec<u16> {
    events.iter().map(|(opcode, _)| *opcode).collect()
}

impl Screen {
    /// A `wl_output` bound at this version, with what the bind told drained
    pub(super) fn output_at(&mut self, version: u32) -> u32 {
        let output = self.client.bind_global_at("wl_output", version);
        self.client.messages();
        output
    }
}
