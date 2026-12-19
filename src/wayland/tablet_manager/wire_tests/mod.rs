// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_tablet_manager_v2` through a fake client

use std::path::PathBuf;

use crate::{
    backend::input::{TabletToolCapabilities, TabletToolDescriptor, TabletToolType},
    input::tablet::TabletDescriptor,
    wayland::{
        fuzz::{Over, client::FuzzClient},
        wire::events_in,
    },
};

mod cursor;
mod grabs;
mod seat;
mod seat_api;
mod tool_events;
mod tool_new;
mod tool_objects;
mod tool_state;

const MANAGER_DESTROY: u16 = 1;
const GET_TABLET_SEAT: u16 = 0;
const TABLET_ADDED: u16 = 0;
const TOOL_ADDED: u16 = 1;

/// A number in the fixed point of the protocol
pub(super) fn fixed(value: f64) -> u32 {
    (value * 256.0) as i32 as u32
}

pub(super) fn tablet() -> TabletDescriptor {
    TabletDescriptor {
        name: "Tablet".to_string(),
        usb_id: Some((0x1234, 0x5678)),
        syspath: Some(PathBuf::from("/sys/tablet")),
    }
}

pub(super) fn pen() -> TabletToolDescriptor {
    TabletToolDescriptor {
        tool_type: TabletToolType::Pen,
        hardware_serial: (7 << 32) + 9,
        hardware_id_wacom: (3 << 32) + 4,
        capabilities: TabletToolCapabilities::PRESSURE | TabletToolCapabilities::TILT,
    }
}

/// A client with a tablet seat
pub(super) struct Desk {
    pub(super) client: FuzzClient,
    pub(super) manager: u32,
    pub(super) seat: u32,
}

impl Desk {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("zwp_tablet_manager_v2")[0];
        let seat = Self::tablet_seat_of(&mut client, manager);
        client.messages();
        Self {
            client,
            manager,
            seat,
        }
    }

    fn tablet_seat_of(client: &mut FuzzClient, manager: u32) -> u32 {
        let wl_seat = client.objects_of("wl_seat")[0];
        client.make(manager, GET_TABLET_SEAT, &[], &[wl_seat])
    }

    /// Another tablet seat of the same client
    pub(super) fn another_seat(&mut self) -> u32 {
        Self::tablet_seat_of(&mut self.client, self.manager)
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    /// The ids the tablet seat announced for the tablets and the tools, in order
    pub(super) fn announced(&mut self, seat: u32) -> (Vec<u32>, Vec<u32>) {
        let events = self.events(seat);
        let ids = |wanted| {
            events
                .iter()
                .filter(|(opcode, _)| *opcode == wanted)
                .map(|(_, words)| words[0])
                .collect()
        };
        (ids(TABLET_ADDED), ids(TOOL_ADDED))
    }
}

/// A tablet and a pen added, a surface of the client, and the ids of the objects of the client
pub(super) struct Drawing {
    pub(super) desk: Desk,
    pub(super) tablet: u32,
    pub(super) tool: u32,
    pub(super) surface: u32,
    pub(super) over: Over,
}

impl Drawing {
    pub(super) fn new() -> Self {
        let mut desk = Desk::new();
        let surface = desk.client.new_surface();
        desk.client.add_tablet(&tablet());
        desk.client.add_tool(&pen());
        let (tablets, tools) = desk.announced(desk.seat);
        let over = Over {
            surface,
            origin: (10.0, 20.0),
            location: (15.0, 25.0),
        };
        Self {
            tablet: tablets[0],
            tool: tools[0],
            desk,
            surface,
            over,
        }
    }

    /// The pen comes into proximity over the surface, and what was sent is dropped
    pub(super) fn entered(serial: u32) -> Self {
        let mut drawing = Self::new();
        drawing
            .desk
            .client
            .tool_enters(&pen(), &tablet(), Some(drawing.over), serial);
        drawing.desk.client.messages();
        drawing
    }

    pub(super) fn tool_events(&mut self) -> Vec<(u16, Vec<u32>)> {
        let tool = self.tool;
        self.desk.events(tool)
    }
}
