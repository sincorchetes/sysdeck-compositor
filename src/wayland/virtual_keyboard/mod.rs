// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Implementation of the `zwp_virtual_keyboard_v1` protocol.
//!
//! A virtual keyboard is exposed as a regular input device instead of being
//! wired straight to the seat. Requests are converted into
//! [`VirtualKeyboardBackend`] [`InputEvent`]s and passed to
//! [`VirtualKeyboardHandler::process_virtual_keyboard_event`] so synthetic
//! input is handled the same way as a real one (making compositor bindings,
//! idle handling, and focus all behave properly).
//!
//! The device shows up (as [`InputEvent::DeviceAdded`]) only after the initial
//! keymap is sent since the keycodes don't mean anything without one. The
//! device is removed when the client destroys the keyboard, after releasing any
//! held keys (see [`InputEvent::DeviceRemoved`]).
//!
//! Modifiers set directly through the `modifiers` request are not reset on
//! DeviceRemoved since the masks are absolute, and a virtual keyboard using the
//! seat's keymap shares its modifier state with the other devices. The
//! compositor is responsible for choosing if/how to reconcile the modifier
//! state on virtual keyboard removal (e.g., by tracking the bits set by it).
//!
//! Some clients (e.g., IMEs like fcitx) grab the keyboard and forward unhandled
//! keys through a virtual keyboard of their own. Those must not be passed back
//! to the grab, otherwise it may loop infinitely.
//!
//! ```ignore
//! let grab_client = seat.input_method().keyboard_grab_client();
//! if grab_client.is_some() && grab_client == device.client() {
//!     keyboard.input_forward_bypassing_grab(state, keycode, key_state, serial, time, true);
//! } else {
//!     keyboard.input_from_source(device.source(), state, keycode, key_state, serial, time, filter);
//! }
//! ```
//!
//! Since the keycodes belong to the client's keymap, not the seat, it must be
//! activated (see [`VirtualKeyboardDevice::keymap`]) before handling them. A
//! client may send the `no_keymap` format to use the existing seat keymap, in
//! which case it will be `None`.
//!
//! Requests with no [`InputEvent`] equivalent are [`InputEvent::Special`] (see
//! [`VirtualKeyboardSpecialEvent`]).
//!
//! ```
//! use sysdeck_compositor::backend::input::InputEvent;
//! use sysdeck_compositor::wayland::virtual_keyboard::{
//!     VirtualKeyboardManagerState, VirtualKeyboardBackend, VirtualKeyboardHandler,
//! };
//! # use sysdeck_compositor::reexports::wayland_server::Display;
//!
//! # struct State;
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//!
//! # let mut display = Display::<State>::new().unwrap();
//! # let display_handle = display.handle();
//!
//! impl VirtualKeyboardHandler for State {
//!     fn process_virtual_keyboard_event(&mut self, event: InputEvent<VirtualKeyboardBackend>) {
//!         // process_input_event(event);
//!     }
//! }
//!
//! // The function decides which clients may create keyboards.
//! VirtualKeyboardManagerState::new::<State, _>(&display_handle, |_client| true);
//! ```

use std::os::unix::io::OwnedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tracing::warn;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::server::{
    zwp_virtual_keyboard_manager_v1::{self, ZwpVirtualKeyboardManagerV1},
    zwp_virtual_keyboard_v1::{self, ZwpVirtualKeyboardV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId,
    backend::GlobalId, protocol::wl_keyboard::KeymapFormat, protocol::wl_seat::WlSeat,
};
use xkbcommon::xkb;

use crate::backend::input::{InputEvent, InputTime, KeyState};
use crate::input::keyboard::{KeyboardSource, KeymapFile};
use crate::wayland::{Dispatch2, GlobalData, GlobalDispatch2};

const MANAGER_VERSION: u32 = 1;

/// The most bytes of keymap text taken from a client (a full xkb keymap is some 100 KiB)
const MAX_KEYMAP_SIZE: usize = 1 << 20;

mod held_keys;
mod input;
mod keyboard;
mod keymap;
mod manager;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wire_tests;

pub use input::{
    VirtualKeyboardBackend, VirtualKeyboardDevice, VirtualKeyboardKeyEvent, VirtualKeyboardSpecialEvent,
};

/// Handler for virtual keyboard input events.
pub trait VirtualKeyboardHandler {
    /// Handle an event from a virtual keyboard.
    ///
    /// Process it the same way as any other
    /// [`InputBackend`](crate::backend::input::InputBackend).
    fn process_virtual_keyboard_event(&mut self, event: InputEvent<VirtualKeyboardBackend>);
}

/// State of wp misc virtual keyboard protocol
#[derive(Debug)]
pub struct VirtualKeyboardManagerState {
    global: GlobalId,
}

/// Data associated with a VirtualKeyboardManager global.
#[allow(missing_debug_implementations)]
pub struct VirtualKeyboardManagerGlobalData {
    filter: Box<dyn for<'c> Fn(&'c Client) -> bool + Send + Sync>,
}

use held_keys::*;
use keyboard::*;
use keymap::*;
