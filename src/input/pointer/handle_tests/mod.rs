// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The pointer handle of a seat, driven by the compositor while a client reads its `wl_pointer`

use super::*;
use crate::wayland::{
    fuzz::{FuzzState, client::FuzzClient},
    wire::events_in,
};

mod click;
mod grab;
mod state;

const GET_POINTER: u16 = 0;
const GET_RELATIVE_POINTER: u16 = 1;
const GET_SWIPE: u16 = 0;
const GET_PINCH: u16 = 1;
// `release` is the third request, and `get_hold_gesture` comes after it
const GET_HOLD: u16 = 3;

// the events of a `wl_pointer`
const ENTER: u16 = 0;
const LEAVE: u16 = 1;
const MOTION: u16 = 2;
const AXIS: u16 = 4;
const FRAME: u16 = 5;

/// What the client read from each of its objects
pub(super) type Events = Vec<(u16, Vec<u32>)>;

/// A client with a `wl_pointer`, the objects of relative motion and of gestures, and a surface
pub(super) struct Pointing {
    pub(super) client: FuzzClient,
    pub(super) pointer: u32,
    pub(super) relative: u32,
    pub(super) swipe: u32,
    pub(super) pinch: u32,
    pub(super) hold: u32,
    pub(super) surface: u32,
}

impl Pointing {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let seat = client.objects_of("wl_seat")[0];
        let pointer = client.make(seat, GET_POINTER, &[], &[]);
        let relatives = client.objects_of("zwp_relative_pointer_manager_v1")[0];
        let relative = client.make(relatives, GET_RELATIVE_POINTER, &[], &[pointer]);
        let gestures = client.objects_of("zwp_pointer_gestures_v1")[0];
        let swipe = client.make(gestures, GET_SWIPE, &[], &[pointer]);
        let pinch = client.make(gestures, GET_PINCH, &[], &[pointer]);
        let hold = client.make(gestures, GET_HOLD, &[], &[pointer]);
        assert_eq!(
            client.protocol_error(),
            None,
            "the client was ended while it made its objects"
        );
        let surface = client.new_surface();
        client.messages();
        Self {
            client,
            pointer,
            relative,
            swipe,
            pinch,
            hold,
            surface,
        }
    }

    /// What `object` got since the last read of the messages
    pub(super) fn events_of(&mut self, object: u32) -> Events {
        events_in(&self.client.messages(), object)
    }

    /// What the `wl_pointer` got since the last call
    pub(super) fn events(&mut self) -> Events {
        let pointer = self.pointer;
        self.events_of(pointer)
    }

    pub(super) fn with<T>(&mut self, f: impl FnOnce(&PointerHandle<FuzzState>, &mut FuzzState) -> T) -> T {
        self.client.with_pointer(f)
    }

    /// A button of the pointer goes down or up
    pub(super) fn button(&mut self, button: u32, pressed: bool, serial: u32) {
        self.with(|pointer, data| {
            pointer.button(
                data,
                &ButtonEvent {
                    serial: Serial::from(serial),
                    time: InputTime::from_millis(1),
                    button,
                    state: if pressed {
                        ButtonState::Pressed
                    } else {
                        ButtonState::Released
                    },
                },
            );
        });
    }
}

/// The opcodes of the events, without their arguments
pub(super) fn opcodes(events: &Events) -> Vec<u16> {
    events.iter().map(|(opcode, _)| *opcode).collect()
}
