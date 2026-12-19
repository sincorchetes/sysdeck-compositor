// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The popups of a toplevel as a window manager tracks them, made by a client through the xdg shell

use wayland_server::protocol::wl_surface::WlSurface;

use super::*;
use crate::{
    utils::Serial,
    wayland::{
        compositor::with_states,
        shell::xdg::{
            XdgPopupSurfaceData,
            wire_tests::{ACK_CONFIGURE, CONFIGURE, PopupWindow, Shell, Window},
        },
    },
};

mod grab_passes;
mod grabs;
mod manager;
mod pointer_grab;

const XDG_POPUP_DESTROY: u16 = 0;
const POPUP_DONE: u16 = 1;
const SURFACE_ATTACH: u16 = 1;
const SURFACE_COMMIT: u16 = 6;
const SET_WINDOW_GEOMETRY: u16 = 3;

/// A client with a toplevel, and the manager of a window manager that tracks the popups it makes
pub(in crate::desktop) struct Menus {
    pub(in crate::desktop) shell: Shell,
    pub(in crate::desktop) window: Window,
    pub(in crate::desktop) manager: PopupManager,
}

impl Menus {
    pub(in crate::desktop) fn new() -> Self {
        let mut shell = Shell::new();
        let window = shell.toplevel();
        shell.client.messages();
        Self {
            shell,
            window,
            manager: PopupManager::default(),
        }
    }

    /// The `wl_surface` of the toplevel
    pub(in crate::desktop) fn root(&self) -> WlSurface {
        self.shell.client.resource::<WlSurface>(self.window.surface)
    }

    /// The `wl_surface` of a popup
    pub(in crate::desktop) fn surface_of(&self, popup: PopupWindow) -> WlSurface {
        self.shell.client.resource::<WlSurface>(popup.surface)
    }

    /// A popup of the toplevel that the manager tracks
    pub(in crate::desktop) fn menu(&mut self) -> (PopupWindow, PopupKind) {
        self.menu_of(self.window.xdg_surface)
    }

    /// A popup of the `xdg_surface` that the manager tracks
    pub(in crate::desktop) fn menu_of(&mut self, parent_xdg: u32) -> (PopupWindow, PopupKind) {
        let positioner = self.shell.positioner(false);
        let window = self.shell.popup_of(parent_xdg, positioner);
        (window, self.track_last_popup())
    }

    /// A popup that has no parent yet, which the manager tracks as one that is not mapped
    pub(super) fn orphan(&mut self) -> (PopupWindow, PopupKind) {
        self.menu_of(0)
    }

    fn track_last_popup(&mut self) -> PopupKind {
        let kind = PopupKind::Xdg(self.shell.client.popups().last().expect("a popup").clone());
        self.manager.track_popup(kind.clone()).expect("a live popup");
        kind
    }

    /// The compositor configures the popup to be `at` from its parent, and the client acks and commits it
    pub(in crate::desktop) fn map(&mut self, window: PopupWindow, kind: &PopupKind, at: (i32, i32)) {
        let PopupKind::Xdg(popup) = kind else {
            panic!("an xdg popup");
        };
        popup.with_pending_state(|state| state.geometry.loc = at.into());
        popup.send_configure().expect("a first configure");
        let serial = self
            .shell
            .events(window.xdg_surface)
            .iter()
            .find(|(opcode, _)| *opcode == CONFIGURE)
            .map(|(_, words)| words[0])
            .expect("a configure");
        self.shell
            .client
            .send(window.xdg_surface, ACK_CONFIGURE, &[serial]);
        let buffer = self.shell.client.shm_buffer(4, 4);
        self.shell
            .client
            .send(window.surface, SURFACE_ATTACH, &[buffer, 0, 0]);
        self.shell.client.send(window.surface, SURFACE_COMMIT, &[]);
        self.shell.client.messages();
        let surface = self.surface_of(window);
        self.manager.commit(&surface);
    }

    /// What the client got on the `xdg_popup` since the last call
    pub(in crate::desktop) fn events(&mut self, popup: PopupWindow) -> Vec<(u16, Vec<u32>)> {
        self.shell.events(popup.popup)
    }

    /// What each popup got since the last call, from one read of the messages
    pub(in crate::desktop) fn events_of(&mut self, popups: &[PopupWindow]) -> Vec<Vec<(u16, Vec<u32>)>> {
        let messages = self.shell.client.messages();
        popups
            .iter()
            .map(|popup| crate::wayland::wire::events_in(&messages, popup.popup))
            .collect()
    }

    pub(in crate::desktop) fn destroy(&mut self, popup: PopupWindow) {
        self.shell.client.send(popup.popup, XDG_POPUP_DESTROY, &[]);
    }

    /// Gives a popup the parent it did not have, as a protocol that makes popups of its own surfaces does
    pub(super) fn adopt(&mut self, popup: PopupWindow, parent: &WlSurface) {
        let surface = self.surface_of(popup);
        with_states(&surface, |states| {
            states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .unwrap()
                .lock()
                .unwrap()
                .parent = Some(parent.clone());
        });
    }
}

pub(super) fn serial(number: u32) -> Serial {
    Serial::from(number)
}
