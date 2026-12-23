// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The window of a desktop, made of the xdg toplevel a client made, with the popups a manager tracks

use wayland_server::protocol::wl_surface::WlSurface;

use super::{super::popup::wire_tests::Menus, *};
use crate::{
    desktop::space::SpaceElement,
    wayland::{shell::xdg::wire_tests::ACK_CONFIGURE, wire::events_in},
};

mod boxes;
mod frames;
mod outputs;
mod render;
mod state;

const SURFACE_ATTACH: u16 = 1;
const SURFACE_COMMIT: u16 = 6;
const SET_WINDOW_GEOMETRY: u16 = 3;

/// A client with a toplevel that the desktop wraps in a [`Window`], and a manager for its popups
pub(in crate::desktop) struct Windowed {
    pub(in crate::desktop) menus: Menus,
    pub(in crate::desktop) window: Window,
}

impl Windowed {
    pub(in crate::desktop) fn new() -> Self {
        let mut menus = Menus::new();
        menus.shell.client.keep_buffers();
        let toplevel = menus.shell.client.toplevels()[0].clone();
        Self {
            menus,
            window: Window::new_wayland_window(toplevel),
        }
    }

    /// The client acks the configure it was sent, gives the window a buffer of `width` by `height` and commits
    pub(in crate::desktop) fn show(&mut self, width: i32, height: i32) {
        let toplevel = self.window.toplevel().expect("a toplevel").clone();
        let serial = toplevel.send_configure();
        let (surface, xdg_surface) = (self.menus.window.surface, self.menus.window.xdg_surface);
        let client = &mut self.menus.shell.client;
        client.send(xdg_surface, ACK_CONFIGURE, &[serial.into()]);
        let buffer = client.shm_buffer(width, height);
        client.send(surface, SURFACE_ATTACH, &[buffer, 0, 0]);
        client.send(surface, SURFACE_COMMIT, &[]);
        client.messages();
        self.window.on_commit();
    }

    /// The client sets the window geometry and commits
    pub(in crate::desktop) fn set_geometry(&mut self, x: u32, y: u32, width: u32, height: u32) {
        let (surface, xdg_surface) = (self.menus.window.surface, self.menus.window.xdg_surface);
        let client = &mut self.menus.shell.client;
        client.send(xdg_surface, SET_WINDOW_GEOMETRY, &[x, y, width, height]);
        client.send(surface, SURFACE_COMMIT, &[]);
        client.messages();
        self.window.on_commit();
    }

    pub(in crate::desktop) fn surface(&self) -> WlSurface {
        self.menus.root()
    }
}

pub(in crate::desktop) fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (w, h).into())
}
