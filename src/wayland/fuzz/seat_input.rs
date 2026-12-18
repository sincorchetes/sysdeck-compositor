// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand, for the tests of the seat: the compositor moves the pointer, presses
//! keys and touches, and the client reads what it is told

use wayland_server::protocol::wl_surface::WlSurface;

use super::client::FuzzClient;
use crate::backend::input::InputTime;
use crate::{
    backend::input::{KeyState, TouchSlot},
    input::{
        keyboard::{FilterResult, Keycode},
        pointer::{AxisFrame, CursorImageStatus, MotionEvent},
        touch::{DownEvent, MotionEvent as TouchMotionEvent, OrientationEvent, ShapeEvent, UpEvent},
    },
    utils::Serial,
};

fn slot(id: u32) -> TouchSlot {
    TouchSlot::from(Some(id))
}

impl FuzzClient {
    /// The cursor images the compositor was asked to show, oldest first
    #[cfg(test)]
    pub(crate) fn cursor_images(&self) -> Vec<CursorImageStatus> {
        self.state.input.cursor.clone()
    }

    /// The keyboard focus goes to a surface of the client, or to nothing
    #[cfg(test)]
    pub(crate) fn keyboard_focus(&mut self, surface: Option<u32>) {
        let surface = surface.map(|id| self.resource::<WlSurface>(id));
        let keyboard = self
            .selection_seat()
            .get_keyboard()
            .expect("the keyboard of the fuzzer");
        keyboard.set_focus(&mut self.state, surface, Serial::from(1));
    }

    /// A key goes down or up on the keyboard, with this serial; `code` is the code of the keymap
    #[cfg(test)]
    pub(crate) fn press_key(&mut self, code: u32, pressed: bool, serial: u32) {
        let keyboard = self
            .selection_seat()
            .get_keyboard()
            .expect("the keyboard of the fuzzer");
        let key_state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
        keyboard.input::<(), _>(
            &mut self.state,
            Keycode::new(code),
            key_state,
            Serial::from(serial),
            InputTime::from_millis(7),
            |_, _, _| FilterResult::Forward,
        );
    }

    /// The pointer leaves every surface
    #[cfg(test)]
    pub(crate) fn pointer_leaves(&mut self) {
        let pointer = self
            .selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer");
        let event = MotionEvent {
            location: (0.0, 0.0).into(),
            serial: Serial::from(2),
            time: InputTime::from_millis(1),
        };
        pointer.motion(&mut self.state, None, &event);
        pointer.frame(&mut self.state);
    }

    /// The pointer scrolls, over the surface it is on
    #[cfg(test)]
    pub(crate) fn pointer_scrolls(&mut self, frame: AxisFrame) {
        let pointer = self
            .selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer");
        pointer.axis(&mut self.state, frame);
        pointer.frame(&mut self.state);
    }

    /// A finger goes down on a surface of the client, at (`x`, `y`) of the surface
    #[cfg(test)]
    pub(crate) fn touch_down(&mut self, surface: u32, id: u32, x: f64, y: f64, serial: u32) {
        let surface = self.resource::<WlSurface>(surface);
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        let event = DownEvent {
            slot: slot(id),
            location: (x, y).into(),
            serial: Serial::from(serial),
            time: InputTime::from_millis(5),
        };
        touch.down(&mut self.state, Some((surface, (0.0, 0.0).into())), &event);
    }

    #[cfg(test)]
    pub(crate) fn touch_up(&mut self, id: u32, serial: u32) {
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        let event = UpEvent {
            slot: slot(id),
            serial: Serial::from(serial),
            time: InputTime::from_millis(6),
        };
        touch.up(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn touch_moves(&mut self, surface: u32, id: u32, x: f64, y: f64) {
        let surface = self.resource::<WlSurface>(surface);
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        let event = TouchMotionEvent {
            slot: slot(id),
            location: (x, y).into(),
            time: InputTime::from_millis(8),
        };
        touch.motion(&mut self.state, Some((surface, (0.0, 0.0).into())), &event);
    }

    #[cfg(test)]
    pub(crate) fn touch_frame(&mut self) {
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        touch.frame(&mut self.state);
    }

    #[cfg(test)]
    pub(crate) fn touch_cancel(&mut self) {
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        touch.cancel(&mut self.state);
    }

    #[cfg(test)]
    pub(crate) fn touch_shape_and_orientation(&mut self, id: u32, major: f64, minor: f64, orientation: f64) {
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        touch.shape(
            &mut self.state,
            &ShapeEvent {
                slot: slot(id),
                major,
                minor,
            },
        );
        touch.orientation(
            &mut self.state,
            &OrientationEvent {
                slot: slot(id),
                orientation,
            },
        );
    }

    /// The seat loses a capability (0 pointer, 1 keyboard, 2 touch) or gets it back
    #[cfg(test)]
    pub(crate) fn change_capability(&mut self, which: u32, present: bool) {
        let mut seat = self.selection_seat();
        match (which, present) {
            (0, true) => drop(seat.add_pointer()),
            (0, false) => seat.remove_pointer(),
            (1, true) => drop(
                seat.add_keyboard(Default::default(), 200, 25)
                    .expect("a keyboard"),
            ),
            (1, false) => seat.remove_keyboard(),
            (2, true) => drop(seat.add_touch()),
            _ => seat.remove_touch(),
        }
    }
}

impl FuzzClient {
    /// The pointer moves to `location` over a surface of the client whose corner is at `origin`
    #[cfg(test)]
    pub(crate) fn pointer_moves_over(&mut self, surface: u32, origin: (f64, f64), location: (f64, f64)) {
        let surface = self.resource::<WlSurface>(surface);
        let pointer = self
            .selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer");
        let event = MotionEvent {
            location: location.into(),
            serial: Serial::from(1),
            time: InputTime::from_millis(1),
        };
        pointer.motion(&mut self.state, Some((surface, origin.into())), &event);
        pointer.frame(&mut self.state);
    }

    /// A finger goes down on a surface of the client whose corner is at `origin`
    #[cfg(test)]
    pub(crate) fn touch_down_over(
        &mut self,
        surface: u32,
        origin: (f64, f64),
        id: u32,
        location: (f64, f64),
    ) {
        let surface = self.resource::<WlSurface>(surface);
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        let event = DownEvent {
            slot: slot(id),
            location: location.into(),
            serial: Serial::from(50),
            time: InputTime::from_millis(5),
        };
        touch.down(&mut self.state, Some((surface, origin.into())), &event);
    }
}
