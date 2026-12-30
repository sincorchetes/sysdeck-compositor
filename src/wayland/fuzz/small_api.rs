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

    /// The compositor sends the answers to `get_information` that wait
    #[cfg(test)]
    pub(crate) fn flush_color_information(&mut self) {
        self.state.capture.color.flush_information();
    }

    /// The compositor offers HDR10 from now on, and describes its output and its surfaces as HDR10
    ///
    /// A manager bound before keeps what it was told; one bound after hears the new set.
    #[cfg(test)]
    pub(crate) fn offer_hdr(&mut self) {
        use wayland_protocols::wp::color_management::v1::server::wp_color_manager_v1::{
            Primaries, TransferFunction,
        };
        self.state.capture.hdr = true;
        self.state
            .capture
            .color
            .set_supported(crate::wayland::color_management::Supported {
                transfers: vec![
                    TransferFunction::Gamma22,
                    TransferFunction::CompoundPower24,
                    TransferFunction::St2084Pq,
                ],
                primaries: vec![Primaries::Srgb, Primaries::Bt2020],
            });
    }

    /// The compositor says the description of the output changed
    #[cfg(test)]
    pub(crate) fn color_output_changed(&mut self) {
        let output = self.state.input.output.clone();
        self.state.capture.color.output_changed(&output);
    }

    /// How many output watchers the color manager keeps, the dead ones included
    #[cfg(test)]
    pub(crate) fn color_output_watchers(&self) -> usize {
        self.state.capture.color.output_watchers()
    }

    /// The compositor says the description preferred for a surface changed
    #[cfg(test)]
    pub(crate) fn color_preferred_changed(
        &mut self,
        surface: u32,
        preferred: &crate::wayland::color_management::ImageDescription,
    ) {
        let surface = self.server_surface(surface);
        self.state.capture.color.preferred_changed(&surface, preferred);
    }

    /// The capture sources the clients made, oldest first
    #[cfg(test)]
    pub(crate) fn capture_sources(
        &self,
    ) -> Vec<(
        crate::wayland::image_capture_source::ImageCaptureSource,
        super::capture::SourceMade,
    )> {
        self.state.capture.made.clone()
    }

    /// The ids of the capture sources the compositor was told were destroyed
    #[cfg(test)]
    pub(crate) fn capture_sources_destroyed(&self) -> Vec<usize> {
        self.state.capture.sources_gone.clone()
    }

    /// The security contexts the clients committed, oldest first
    #[cfg(test)]
    pub(crate) fn security_contexts(&self) -> Vec<crate::wayland::security_context::SecurityContext> {
        self.state.tools.contexts.clone()
    }

    /// What the compositor was told about the popups of the input method, oldest first
    #[cfg(test)]
    pub(crate) fn popup_calls(&self) -> Vec<super::tools::PopupCall> {
        self.state.tools.popups.clone()
    }

    /// What the virtual keyboards did, oldest first
    #[cfg(test)]
    pub(crate) fn keyboard_events(&self) -> &[super::KeyboardSeen] {
        &self.state.tools.keyboards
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
