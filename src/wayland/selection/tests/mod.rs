// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The selection protocols through a fake client: what a client sends and the events it gets

use std::os::fd::OwnedFd;

use crate::wayland::{
    fuzz::client::FuzzClient,
    wire::{events_in, string_of, string_words},
};

mod data_control;
mod dnd;
mod dnd_edges;
mod dnd_grab;
mod edges;
mod focused;
mod focused_compositor;

/// The names and opcodes of one of the four protocols that move a selection
pub(super) struct Protocol {
    pub(super) manager: &'static str,
    pub(super) create_source: u16,
    pub(super) get_device: u16,
    pub(super) set_selection: u16,
    pub(super) data_offer: u16,
    pub(super) selection: u16,
    pub(super) send: u16,
    pub(super) cancelled: u16,
    pub(super) receive: u16,
    pub(super) device_destroy: u16,
}

pub(super) const DATA_DEVICE: Protocol = Protocol {
    manager: "wl_data_device_manager",
    create_source: 0,
    get_device: 1,
    set_selection: 1,
    data_offer: 0,
    selection: 5,
    send: 1,
    cancelled: 2,
    receive: 1,
    device_destroy: 2,
};

pub(super) const PRIMARY: Protocol = Protocol {
    manager: "zwp_primary_selection_device_manager_v1",
    create_source: 0,
    get_device: 1,
    set_selection: 0,
    data_offer: 0,
    selection: 1,
    send: 0,
    cancelled: 1,
    receive: 0,
    device_destroy: 1,
};

pub(super) const WLR: Protocol = Protocol {
    manager: "zwlr_data_control_manager_v1",
    create_source: 0,
    get_device: 1,
    set_selection: 0,
    data_offer: 0,
    selection: 1,
    send: 0,
    cancelled: 1,
    receive: 0,
    device_destroy: 1,
};

pub(super) const EXT: Protocol = Protocol {
    manager: "ext_data_control_manager_v1",
    ..WLR
};

pub(super) const SOURCE_OFFER: u16 = 0;
pub(super) const SOURCE_DESTROY: u16 = 1;
pub(super) const OFFER_EVENT: u16 = 0;

/// A client with the globals of the selection protocols
pub(super) struct Clip {
    pub(super) client: FuzzClient,
}

impl Clip {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        client.messages();
        Self { client }
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    fn manager(&self, protocol: &Protocol) -> u32 {
        self.client.objects_of(protocol.manager)[0]
    }

    pub(super) fn seat(&self) -> u32 {
        self.client.objects_of("wl_seat")[0]
    }

    /// A device of the protocol for the seat
    pub(super) fn device(&mut self, protocol: &Protocol) -> u32 {
        let (manager, seat) = (self.manager(protocol), self.seat());
        self.client.make(manager, protocol.get_device, &[], &[seat])
    }

    /// A source of the protocol that offers these mime types
    pub(super) fn source(&mut self, protocol: &Protocol, mime_types: &[&str]) -> u32 {
        let manager = self.manager(protocol);
        let source = self.client.make(manager, protocol.create_source, &[], &[]);
        for mime_type in mime_types {
            self.client.send(source, SOURCE_OFFER, &string_words(mime_type));
        }
        source
    }

    /// A client sets the selection of the device to `source`
    pub(super) fn set(&mut self, protocol: &Protocol, device: u32, source: u32) {
        self.client.send(device, protocol.set_selection, &[source, 0]);
    }

    /// `receive` on an offer; gives the end of the pipe the data is read from
    pub(super) fn receive(&mut self, protocol: &Protocol, offer: u32, mime_type: &str) -> std::fs::File {
        let (read, write) = pipe();
        self.client
            .send_with_fds(offer, protocol.receive, &string_words(mime_type), &[write]);
        std::fs::File::from(read)
    }
}

/// A pipe: the end to read and the end to write
pub(super) fn pipe() -> (OwnedFd, OwnedFd) {
    rustix::pipe::pipe().expect("a pipe")
}

/// The mime types an offer announced, in order
pub(super) fn mime_types(events: &[(u16, Vec<u32>)]) -> Vec<String> {
    events
        .iter()
        .filter(|(opcode, _)| *opcode == OFFER_EVENT)
        .map(|(_, words)| string_of(words))
        .collect()
}
