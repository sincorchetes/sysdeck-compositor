// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The text input of the compositor of the fuzzer: it records what the clients enable, and the client driven by hand to
//! focus, to act as the input method and to answer

use wayland_protocols::wp::text_input::zv3::server::zwp_text_input_v3::{ContentHint, ContentPurpose};
use wayland_server::protocol::wl_surface::WlSurface;

use super::{client::FuzzClient, state::FuzzState};
use crate::wayland::text_input::{TextInputActivation, TextInputSeat};

/// What the compositor was told about the text inputs
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TextCall {
    /// A text input was enabled, with the hint bits and the purpose of its content if it said them
    Activated(Option<(u32, ContentPurpose)>),
    Deactivated,
}

impl TextInputActivation for FuzzState {
    fn activated(&mut self, content_type: Option<(ContentHint, ContentPurpose)>) {
        self.input.text_calls.push(TextCall::Activated(
            content_type.map(|(hint, purpose)| (hint.bits(), purpose)),
        ));
    }

    fn deactivated(&mut self) {
        self.input.text_calls.push(TextCall::Deactivated);
    }
}

impl FuzzClient {
    #[cfg(test)]
    pub(crate) fn text_calls(&self) -> Vec<TextCall> {
        self.state.input.text_calls.clone()
    }

    /// The text input focus goes to a surface of the client, or to none
    #[cfg(test)]
    pub(crate) fn text_focus(&mut self, surface: Option<u32>) {
        let surface = surface.map(|id| self.resource::<WlSurface>(id));
        self.selection_seat().text_input().set_focus(surface);
    }

    /// The compositor acts as the input method of the seat, or stops doing it
    #[cfg(test)]
    pub(crate) fn compositor_is_the_input_method(&mut self, active: bool) {
        self.selection_seat()
            .text_input()
            .set_compositor_input_method(active);
    }

    /// Whether the compositor acts as the input method of the seat
    #[cfg(test)]
    pub(crate) fn compositor_input_method(&self) -> bool {
        self.selection_seat().text_input().compositor_input_method()
    }

    /// The input method handle of the seat
    #[cfg(test)]
    pub(crate) fn input_method(&self) -> crate::wayland::input_method::InputMethodHandle {
        use crate::wayland::input_method::InputMethodSeat;
        self.selection_seat().input_method().clone()
    }

    /// The input method is done: the text input of the focus is told, or told to discard what it sent
    #[cfg(test)]
    pub(crate) fn text_input_done(&mut self, discard: bool) {
        self.selection_seat().text_input().done(discard);
    }

    /// The serial the active text input has, or this one when none is
    #[cfg(test)]
    pub(crate) fn active_text_serial_or(&self, default: u32) -> u32 {
        let mut serial = 0;
        self.selection_seat()
            .text_input()
            .active_text_input_serial_or_default(default, |s| serial = s);
        serial
    }

    /// The number of text inputs of the focus and of the active one
    #[cfg(test)]
    pub(crate) fn text_inputs_of_focus(&self) -> (usize, usize) {
        let handle = self.selection_seat().text_input().clone();
        let (mut focused, mut active) = (0, 0);
        handle.with_focused_text_input(|_, _| focused += 1);
        handle.with_active_text_input(|_, _| active += 1);
        (focused, active)
    }
}
