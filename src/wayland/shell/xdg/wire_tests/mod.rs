// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The xdg shell through a fake client: `xdg_wm_base`, `xdg_surface`, `xdg_toplevel` and `xdg_popup`

use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

mod decoration;
mod dialog;
mod popup_configure;
pub(crate) mod popups;
mod toplevel_api;
mod toplevel_requests;
mod toplevel_sizes;
mod wm_base;
mod xdg_surface;

// the opcodes of xdg_wm_base
pub(crate) const WM_BASE_DESTROY: u16 = 0;
pub(crate) const CREATE_POSITIONER: u16 = 1;
pub(crate) const GET_XDG_SURFACE: u16 = 2;
pub(crate) const PONG: u16 = 3;
// the opcodes of xdg_surface
pub(crate) const XDG_SURFACE_DESTROY: u16 = 0;
pub(crate) const GET_TOPLEVEL: u16 = 1;
pub(crate) const SET_WINDOW_GEOMETRY: u16 = 3;
pub(crate) const ACK_CONFIGURE: u16 = 4;
// the opcode of the `configure` event of an xdg_surface, an xdg_toplevel, an xdg_popup and a decoration
pub(crate) const CONFIGURE: u16 = 0;

/// A toplevel the client made: its `wl_surface`, `xdg_surface` and `xdg_toplevel`
#[derive(Clone, Copy)]
pub(crate) struct Window {
    pub(crate) surface: u32,
    pub(crate) xdg_surface: u32,
    pub(crate) toplevel: u32,
}

/// A client of the xdg shell
pub(crate) struct Shell {
    pub(crate) client: FuzzClient,
}

impl Shell {
    pub(crate) fn new() -> Self {
        let mut client = FuzzClient::new();
        client.messages();
        Self { client }
    }

    pub(crate) fn wm_base(&self) -> u32 {
        self.client.objects_of("xdg_wm_base")[0]
    }

    pub(crate) fn surface(&mut self) -> u32 {
        self.client.new_surface()
    }

    pub(crate) fn xdg_surface(&mut self, surface: u32) -> u32 {
        let wm_base = self.wm_base();
        self.client.make(wm_base, GET_XDG_SURFACE, &[], &[surface])
    }

    /// A toplevel with its first configure sent by the compositor
    pub(crate) fn toplevel(&mut self) -> Window {
        let surface = self.surface();
        let xdg_surface = self.xdg_surface(surface);
        let toplevel = self.client.make(xdg_surface, GET_TOPLEVEL, &[], &[]);
        Window {
            surface,
            xdg_surface,
            toplevel,
        }
    }

    pub(crate) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }
}

// the opcodes of xdg_positioner
const SET_SIZE: u16 = 1;
const SET_ANCHOR_RECT: u16 = 2;
const SET_REACTIVE: u16 = 7;
pub(crate) const GET_POPUP: u16 = 2;

/// A popup the client made: its `wl_surface`, `xdg_surface` and `xdg_popup`
#[derive(Clone, Copy)]
pub(crate) struct PopupWindow {
    pub(crate) surface: u32,
    pub(crate) xdg_surface: u32,
    pub(crate) popup: u32,
}

impl Shell {
    /// A positioner with a size of 30 by 20 and an anchor rectangle, which is all a popup needs
    pub(crate) fn positioner(&mut self, reactive: bool) -> u32 {
        let wm_base = self.wm_base();
        let positioner = self.client.make(wm_base, CREATE_POSITIONER, &[], &[]);
        self.client.send(positioner, SET_SIZE, &[30, 20]);
        self.client.send(positioner, SET_ANCHOR_RECT, &[5, 5, 10, 10]);
        if reactive {
            self.client.send(positioner, SET_REACTIVE, &[]);
        }
        positioner
    }

    /// A popup of the `xdg_surface` `parent` (0 for none), made with the positioner
    pub(crate) fn popup_of(&mut self, parent: u32, positioner: u32) -> PopupWindow {
        let surface = self.surface();
        let xdg_surface = self.xdg_surface(surface);
        let popup = self
            .client
            .make(xdg_surface, GET_POPUP, &[], &[parent, positioner]);
        PopupWindow {
            surface,
            xdg_surface,
            popup,
        }
    }

    /// A popup of the toplevel
    pub(crate) fn popup(&mut self, parent: Window) -> PopupWindow {
        let positioner = self.positioner(false);
        self.popup_of(parent.xdg_surface, positioner)
    }
}
