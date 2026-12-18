// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The xdg shell through a fake client: `xdg_wm_base`, `xdg_surface`, `xdg_toplevel` and `xdg_popup`

use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

mod toplevel_api;
mod toplevel_requests;
mod toplevel_sizes;
mod wm_base;
mod xdg_surface;

// the opcodes of xdg_wm_base
pub(super) const WM_BASE_DESTROY: u16 = 0;
pub(super) const CREATE_POSITIONER: u16 = 1;
pub(super) const GET_XDG_SURFACE: u16 = 2;
pub(super) const PONG: u16 = 3;
// the opcodes of xdg_surface
pub(super) const XDG_SURFACE_DESTROY: u16 = 0;
pub(super) const GET_TOPLEVEL: u16 = 1;
pub(super) const SET_WINDOW_GEOMETRY: u16 = 3;
pub(super) const ACK_CONFIGURE: u16 = 4;

/// A toplevel the client made: its `wl_surface`, `xdg_surface` and `xdg_toplevel`
#[derive(Clone, Copy)]
pub(super) struct Window {
    pub(super) surface: u32,
    pub(super) xdg_surface: u32,
    pub(super) toplevel: u32,
}

/// A client of the xdg shell
pub(super) struct Shell {
    pub(super) client: FuzzClient,
}

impl Shell {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        client.messages();
        Self { client }
    }

    pub(super) fn wm_base(&self) -> u32 {
        self.client.objects_of("xdg_wm_base")[0]
    }

    pub(super) fn surface(&mut self) -> u32 {
        self.client.new_surface()
    }

    pub(super) fn xdg_surface(&mut self, surface: u32) -> u32 {
        let wm_base = self.wm_base();
        self.client.make(wm_base, GET_XDG_SURFACE, &[], &[surface])
    }

    /// A toplevel with its first configure sent by the compositor
    pub(super) fn toplevel(&mut self) -> Window {
        let surface = self.surface();
        let xdg_surface = self.xdg_surface(surface);
        let toplevel = self.client.make(xdg_surface, GET_TOPLEVEL, &[], &[]);
        Window {
            surface,
            xdg_surface,
            toplevel,
        }
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }
}
