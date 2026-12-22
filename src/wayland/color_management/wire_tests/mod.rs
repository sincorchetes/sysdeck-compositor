// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_color_manager_v1` through a fake client

use super::ImageDescription;
use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

mod creator;
mod hdr;
mod manager;
mod output;
mod surface;

// the requests of wp_color_manager_v1
const GET_OUTPUT: u16 = 1;
const GET_SURFACE: u16 = 2;
const GET_SURFACE_FEEDBACK: u16 = 3;
const CREATE_ICC_CREATOR: u16 = 4;
const CREATE_PARAMETRIC_CREATOR: u16 = 5;
const CREATE_WINDOWS_SCRGB: u16 = 6;

// the events of the image description objects
const READY: u16 = 1;
const READY2: u16 = 2;

const GAMMA22: u32 = 2;
const COMPOUND_POWER_24: u32 = 14;
const SRGB_V1: u32 = 9;
const PQ: u32 = 11;
const PRIMARIES_SRGB: u32 = 1;
const PRIMARIES_BT2020: u32 = 6;

/// A client of the color manager
pub(super) struct Colors {
    pub(super) client: FuzzClient,
    pub(super) manager: u32,
}

impl Colors {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("wp_color_manager_v1")[0];
        client.messages();
        Self { client, manager }
    }

    /// A client that binds the manager at a version of its own; what the bind announced is given too
    pub(super) fn at_version(version: u32) -> (Self, Vec<(u16, Vec<u32>)>) {
        let mut client = FuzzClient::new();
        let manager = client.bind_global_at("wp_color_manager_v1", version);
        let announced = events_in(&client.messages(), manager);
        (Self { client, manager }, announced)
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    /// The description of the output, as the compositor gave it
    pub(super) fn output_description(&mut self) -> u32 {
        let output = self.client.objects_of("wl_output")[0];
        let object = self.client.make(self.manager, GET_OUTPUT, &[], &[output]);
        let description = self.client.make(object, 1, &[], &[]);
        self.client.messages();
        description
    }

    /// The words of the event that says a description is ready, for this version of the protocol
    pub(super) fn ready_event(version: u32, description: &ImageDescription) -> (u16, Vec<u32>) {
        if version >= 2 {
            let identity = description.identity();
            (READY2, vec![(identity >> 32) as u32, identity as u32])
        } else {
            (READY, vec![description.identity_32()])
        }
    }
}
