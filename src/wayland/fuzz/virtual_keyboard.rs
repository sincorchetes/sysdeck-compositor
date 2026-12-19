// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the compositor is told about virtual keyboards

use crate::{
    backend::input::{Event, InputEvent, KeyState, KeyboardKeyEvent},
    wayland::virtual_keyboard::{VirtualKeyboardBackend, VirtualKeyboardDevice, VirtualKeyboardSpecialEvent},
};

use super::state::FuzzState;

/// An event of a virtual keyboard, as the compositor got it
#[derive(Debug)]
pub(crate) enum KeyboardSeen {
    Added(VirtualKeyboardDevice),
    Removed(VirtualKeyboardDevice),
    KeymapChanged(VirtualKeyboardDevice),
    Key {
        device: VirtualKeyboardDevice,
        time: u32,
        /// The key code the compositor reads, which is the key of the protocol plus 8
        key: u32,
        count: u32,
        state: KeyState,
    },
    Modifiers {
        device: VirtualKeyboardDevice,
        masks: [u32; 4],
    },
}

impl KeyboardSeen {
    /// The device the event is about
    pub(crate) fn device(&self) -> &VirtualKeyboardDevice {
        match self {
            Self::Added(device)
            | Self::Removed(device)
            | Self::KeymapChanged(device)
            | Self::Key { device, .. }
            | Self::Modifiers { device, .. } => device,
        }
    }
}

impl FuzzState {
    pub(super) fn note_virtual_keyboard(&mut self, event: InputEvent<VirtualKeyboardBackend>) {
        let seen = match event {
            InputEvent::DeviceAdded { device } => KeyboardSeen::Added(device),
            InputEvent::DeviceRemoved { device } => KeyboardSeen::Removed(device),
            InputEvent::Keyboard { event } => KeyboardSeen::Key {
                device: event.device(),
                time: event.time().millis(),
                key: event.key_code().raw(),
                count: event.count(),
                state: event.state(),
            },
            InputEvent::Special(VirtualKeyboardSpecialEvent::KeymapChanged { device }) => {
                KeyboardSeen::KeymapChanged(device)
            }
            InputEvent::Special(VirtualKeyboardSpecialEvent::Modifiers {
                device,
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
            }) => KeyboardSeen::Modifiers {
                device,
                masks: [mods_depressed, mods_latched, mods_locked, group],
            },
            _ => return,
        };
        self.tools.keyboards.push(seen);
    }
}
