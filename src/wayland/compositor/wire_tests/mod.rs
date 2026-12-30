// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_compositor`, `wl_surface`, `wl_region` and `wl_subcompositor` through a fake client

use wayland_server::protocol::{wl_region::WlRegion, wl_surface::WlSurface};

use super::{RegionAttributes, SurfaceAttributes, get_region_attributes, with_states};
use crate::wayland::fuzz::client::FuzzClient;

mod client_state;
mod commits;
mod committed_caps;
mod hooks;
mod regions;
mod subsurfaces;
mod surface_fns;
mod surface_requests;

const CREATE_SURFACE: u16 = 0;
const CREATE_REGION: u16 = 1;
const GET_SUBSURFACE: u16 = 1;

// the opcodes of wl_surface
const ATTACH: u16 = 1;
const DAMAGE: u16 = 2;
const FRAME: u16 = 3;
const SET_OPAQUE_REGION: u16 = 4;
const SET_INPUT_REGION: u16 = 5;
const COMMIT: u16 = 6;
const SET_BUFFER_TRANSFORM: u16 = 7;
const SET_BUFFER_SCALE: u16 = 8;
const DAMAGE_BUFFER: u16 = 9;
const OFFSET: u16 = 10;

/// A client of the compositor
pub(super) struct Wire {
    pub(super) client: FuzzClient,
}

impl Wire {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        client.messages();
        Self { client }
    }

    fn global(&self, interface: &str) -> u32 {
        self.client.objects_of(interface)[0]
    }

    pub(super) fn surface(&mut self) -> u32 {
        let compositor = self.global("wl_compositor");
        self.client.make(compositor, CREATE_SURFACE, &[], &[])
    }

    pub(super) fn region(&mut self) -> u32 {
        let compositor = self.global("wl_compositor");
        self.client.make(compositor, CREATE_REGION, &[], &[])
    }

    /// `child` becomes a subsurface of `parent`; gives the id of the `wl_subsurface`
    pub(super) fn subsurface(&mut self, child: u32, parent: u32) -> u32 {
        let subcompositor = self.global("wl_subcompositor");
        self.client
            .make(subcompositor, GET_SUBSURFACE, &[], &[child, parent])
    }

    pub(super) fn send(&mut self, object: u32, opcode: u16, words: &[i32]) {
        let words: Vec<u32> = words.iter().map(|word| *word as u32).collect();
        self.client.send(object, opcode, &words);
    }

    /// The server side of a surface, after the requests are handled
    pub(super) fn server_surface(&mut self, id: u32) -> WlSurface {
        self.client.messages();
        self.client.resource::<WlSurface>(id)
    }

    pub(super) fn attributes<T>(&mut self, id: u32, read: impl FnOnce(&SurfaceAttributes) -> T) -> T {
        let surface = self.server_surface(id);
        with_states(&surface, |states| {
            read(states.cached_state.get::<SurfaceAttributes>().pending())
        })
    }

    pub(super) fn current<T>(&mut self, id: u32, read: impl FnOnce(&SurfaceAttributes) -> T) -> T {
        let surface = self.server_surface(id);
        with_states(&surface, |states| {
            read(states.cached_state.get::<SurfaceAttributes>().current())
        })
    }

    pub(super) fn region_of(&mut self, id: u32) -> RegionAttributes {
        self.client.messages();
        get_region_attributes(&self.client.resource::<WlRegion>(id))
    }
}

impl Wire {
    /// A shm buffer of `width` by `height` pixels in argb8888
    pub(super) fn buffer(&mut self, width: i32, height: i32) -> u32 {
        let shm = self.global("wl_shm");
        let size = (width * height * 4) as u32;
        let file = tempfile::tempfile().unwrap();
        file.set_len(u64::from(size)).unwrap();
        let pool = self
            .client
            .make_with_fds(shm, 0, &[], &[size], &[std::os::fd::OwnedFd::from(file)]);
        self.client.make(
            pool,
            0,
            &[],
            &[0, width as u32, height as u32, (width * 4) as u32, 0],
        )
    }
}
