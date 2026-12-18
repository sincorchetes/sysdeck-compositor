// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the compositor saw of the small protocols (idle inhibit), and the surfaces, for the tests

use super::client::FuzzClient;
#[cfg(test)]
use super::more::IdleCall;
#[cfg(test)]
use crate::wayland::compositor::{SurfaceAttributes, with_states};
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

    /// What the compositor was told about idle inhibitors, oldest first
    #[cfg(test)]
    pub(crate) fn idle_calls(&self) -> Vec<IdleCall> {
        self.state.more.idle_calls.clone()
    }
}
