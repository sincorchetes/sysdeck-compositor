// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the compositor saw of the small protocols (idle inhibit), and the surfaces, for the tests

use super::client::FuzzClient;
#[cfg(test)]
use super::more::IdleCall;
#[cfg(test)]
use crate::wayland::compositor::{SurfaceAttributes, with_states};
#[cfg(test)]
use crate::wayland::keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitorSeat;
use wayland_server::protocol::wl_surface::WlSurface;

impl FuzzClient {
    /// The server side of a surface of the client, after the requests it sent are handled
    #[cfg(test)]
    pub(crate) fn server_surface(&mut self, id: u32) -> WlSurface {
        self.messages();
        self.resource::<WlSurface>(id)
    }

    /// The buffer scale a surface of the client has once its commits are applied
    #[cfg(test)]
    pub(crate) fn current_buffer_scale(&mut self, id: u32) -> i32 {
        let surface = self.server_surface(id);
        with_states(&surface, |states| {
            states
                .cached_state
                .get::<SurfaceAttributes>()
                .current()
                .buffer_scale
        })
    }

    /// Whether an active inhibitor holds the keyboard shortcuts of the seat
    #[cfg(test)]
    pub(crate) fn shortcuts_inhibited(&self) -> bool {
        self.selection_seat().keyboard_shortcuts_inhibited()
    }

    /// The shortcuts inhibitor the seat has for a surface
    #[cfg(test)]
    pub(crate) fn shortcuts_inhibitor_of(
        &self,
        surface: &WlSurface,
    ) -> Option<crate::wayland::keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitor> {
        self.selection_seat()
            .keyboard_shortcuts_inhibitor_for_surface(surface)
    }

    /// The compositor lists a new toplevel window
    #[cfg(test)]
    pub(crate) fn list_toplevel(
        &mut self,
        title: &str,
        app_id: &str,
    ) -> crate::wayland::foreign_toplevel_list::ForeignToplevelHandle {
        self.state
            .more
            .toplevel_list
            .new_toplevel::<super::state::FuzzState>(title, app_id)
    }

    /// The compositor takes a toplevel window out of the list
    #[cfg(test)]
    pub(crate) fn unlist_toplevel(
        &mut self,
        handle: &crate::wayland::foreign_toplevel_list::ForeignToplevelHandle,
    ) {
        self.state.more.toplevel_list.remove_toplevel(handle);
    }

    /// The server side of the client itself
    #[cfg(test)]
    pub(crate) fn server_client(&self) -> wayland_server::Client {
        self.client.clone()
    }

    /// The handle of the display of the compositor
    #[cfg(test)]
    pub(crate) fn display_handle(&self) -> wayland_server::DisplayHandle {
        self.display.handle()
    }

    /// The surface of every ring of the system bell, oldest first
    #[cfg(test)]
    pub(crate) fn bell_calls(&self) -> Vec<Option<u32>> {
        self.state.more.bell_calls.clone()
    }

    /// What the compositor was told about idle inhibitors, oldest first
    #[cfg(test)]
    pub(crate) fn idle_calls(&self) -> Vec<IdleCall> {
        self.state.more.idle_calls.clone()
    }
}
