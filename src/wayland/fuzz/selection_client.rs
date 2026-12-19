// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand, for the tests of the selection protocols

use std::os::fd::OwnedFd;

use wayland_server::protocol::{wl_seat::WlSeat, wl_surface::WlSurface};

use super::{client::FuzzClient, selection::Call, state::FuzzState};
use crate::{
    backend::input::{ButtonState, InputTime},
    input::{
        Seat,
        pointer::{ButtonEvent, MotionEvent},
    },
    utils::Serial,
    wayland::selection::{
        SelectionTarget,
        data_device::{
            clear_data_device_selection, current_data_device_selection_userdata,
            request_data_device_client_selection, set_data_device_focus, set_data_device_selection,
        },
        primary_selection::{
            clear_primary_selection, current_primary_selection_userdata, request_primary_client_selection,
            set_primary_focus, set_primary_selection,
        },
    },
};

impl FuzzClient {
    pub(super) fn selection_seat(&self) -> Seat<FuzzState> {
        let id = self.objects_of("wl_seat")[0];
        Seat::from_resource(&self.resource::<WlSeat>(id)).expect("the seat of the fuzzer")
    }

    /// Sends a request with file descriptors and no new object
    pub(crate) fn send_with_fds(&mut self, object: u32, opcode: u16, words: &[u32], fds: &[OwnedFd]) {
        self.write(object, opcode, words, fds);
    }

    /// Gives this client the keyboard focus, on a new surface, and the focus of the clipboard and the
    /// primary selection, as a compositor does when the focus changes
    pub(crate) fn focus_selection(&mut self) -> u32 {
        let id = self.new_surface();
        let surface = self.resource::<WlSurface>(id);
        let (seat, handle) = (self.selection_seat(), self.display.handle());
        let keyboard = seat.get_keyboard().expect("the keyboard of the fuzzer");
        keyboard.set_focus(&mut self.state, Some(surface), Serial::from(1));
        set_data_device_focus::<FuzzState>(&handle, &seat, Some(self.client.clone()));
        set_primary_focus::<FuzzState>(&handle, &seat, Some(self.client.clone()));
        id
    }

    /// A new surface of the client
    pub(crate) fn new_surface(&mut self) -> u32 {
        let compositor = self.objects_of("wl_compositor")[0];
        let surface = self.make(compositor, 0, &[], &[]);
        self.messages();
        surface
    }

    /// The pointer moves to (`x`, `y`) over a surface of the client, whose corner is at the origin
    pub(crate) fn pointer_moves(&mut self, surface: u32, x: f64, y: f64) {
        let surface = self.resource::<WlSurface>(surface);
        let pointer = self
            .selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer");
        let event = MotionEvent {
            location: (x, y).into(),
            serial: Serial::from(1),
            time: InputTime::from_millis(1),
        };
        pointer.motion(&mut self.state, Some((surface, (0.0, 0.0).into())), &event);
        pointer.frame(&mut self.state);
    }

    /// The left button of the pointer goes down or up, with this serial
    pub(crate) fn pointer_button(&mut self, pressed: bool, serial: u32) {
        let pointer = self
            .selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer");
        let event = ButtonEvent {
            serial: Serial::from(serial),
            time: InputTime::from_millis(1),
            button: 0x110,
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
        };
        pointer.button(&mut self.state, &event);
        pointer.frame(&mut self.state);
    }

    /// Takes the focus of the selection away from every client
    pub(crate) fn unfocus_selection(&mut self) {
        let (seat, handle) = (self.selection_seat(), self.display.handle());
        set_data_device_focus::<FuzzState>(&handle, &seat, None);
        set_primary_focus::<FuzzState>(&handle, &seat, None);
    }

    /// What each drop was made on, printed, oldest first
    pub(crate) fn drop_targets(&self) -> Vec<Option<String>> {
        self.state.selection.drop_targets.clone()
    }

    /// What the compositor was told about the selection, oldest first
    pub(crate) fn selection_calls(&self) -> Vec<Call> {
        self.state.selection.calls.clone()
    }

    /// The compositor sets a selection of its own, with these mime types
    pub(crate) fn compositor_sets(&mut self, ty: SelectionTarget, mime_types: &[&str]) {
        let (seat, handle) = (self.selection_seat(), self.display.handle());
        let mime_types = mime_types.iter().map(|mime| (*mime).to_owned()).collect();
        match ty {
            SelectionTarget::Clipboard => {
                set_data_device_selection::<FuzzState>(&handle, &seat, mime_types, ())
            }
            SelectionTarget::Primary => set_primary_selection::<FuzzState>(&handle, &seat, mime_types, ()),
        }
    }

    /// Whether the selection of this kind is one the compositor set (the user data it gave is there)
    pub(crate) fn compositor_selection_is_set(&self, ty: SelectionTarget) -> bool {
        let seat = self.selection_seat();
        match ty {
            SelectionTarget::Clipboard => {
                current_data_device_selection_userdata::<FuzzState>(&seat).is_some()
            }
            SelectionTarget::Primary => current_primary_selection_userdata::<FuzzState>(&seat).is_some(),
        }
    }

    /// The compositor clears the selection it or a client set
    pub(crate) fn compositor_clears(&mut self, ty: SelectionTarget) {
        let (seat, handle) = (self.selection_seat(), self.display.handle());
        match ty {
            SelectionTarget::Clipboard => clear_data_device_selection::<FuzzState>(&handle, &seat),
            SelectionTarget::Primary => clear_primary_selection::<FuzzState>(&handle, &seat),
        }
    }

    /// The compositor asks the client that set the selection to write it in `mime_type` to `fd`
    pub(crate) fn compositor_reads(
        &mut self,
        ty: SelectionTarget,
        mime_type: &str,
        fd: OwnedFd,
    ) -> Result<(), String> {
        let seat = self.selection_seat();
        let mime_type = mime_type.to_owned();
        match ty {
            SelectionTarget::Clipboard => {
                request_data_device_client_selection::<FuzzState>(&seat, mime_type, fd)
                    .map_err(|error| format!("{error:?}"))
            }
            SelectionTarget::Primary => request_primary_client_selection::<FuzzState>(&seat, mime_type, fd)
                .map_err(|error| format!("{error:?}")),
        }
    }
}
