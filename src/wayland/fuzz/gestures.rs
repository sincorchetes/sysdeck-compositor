// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand: the compositor makes gestures and relative motions on the pointer

use super::client::FuzzClient;
use crate::{
    backend::input::InputTime,
    input::pointer::{
        GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent,
        GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent,
        PointerHandle, RelativeMotionEvent,
    },
    utils::Serial,
};

use super::state::FuzzState;

fn time() -> InputTime {
    InputTime::from_millis(11)
}

impl FuzzClient {
    fn gesture_pointer(&self) -> PointerHandle<FuzzState> {
        self.selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer")
    }

    #[cfg(test)]
    pub(crate) fn swipe_begin(&mut self, serial: u32, fingers: u32) {
        let event = GestureSwipeBeginEvent {
            serial: Serial::from(serial),
            time: time(),
            fingers,
        };
        self.gesture_pointer()
            .gesture_swipe_begin(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn swipe_update(&mut self, dx: f64, dy: f64) {
        let event = GestureSwipeUpdateEvent {
            time: time(),
            delta: (dx, dy).into(),
        };
        self.gesture_pointer()
            .gesture_swipe_update(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn swipe_end(&mut self, serial: u32, cancelled: bool) {
        let event = GestureSwipeEndEvent {
            serial: Serial::from(serial),
            time: time(),
            cancelled,
        };
        self.gesture_pointer().gesture_swipe_end(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn pinch_begin(&mut self, serial: u32, fingers: u32) {
        let event = GesturePinchBeginEvent {
            serial: Serial::from(serial),
            time: time(),
            fingers,
        };
        self.gesture_pointer()
            .gesture_pinch_begin(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn pinch_update(&mut self, dx: f64, dy: f64, scale: f64, rotation: f64) {
        let event = GesturePinchUpdateEvent {
            time: time(),
            delta: (dx, dy).into(),
            scale,
            rotation,
        };
        self.gesture_pointer()
            .gesture_pinch_update(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn pinch_end(&mut self, serial: u32, cancelled: bool) {
        let event = GesturePinchEndEvent {
            serial: Serial::from(serial),
            time: time(),
            cancelled,
        };
        self.gesture_pointer().gesture_pinch_end(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn hold_begin(&mut self, serial: u32, fingers: u32) {
        let event = GestureHoldBeginEvent {
            serial: Serial::from(serial),
            time: time(),
            fingers,
        };
        self.gesture_pointer().gesture_hold_begin(&mut self.state, &event);
    }

    #[cfg(test)]
    pub(crate) fn hold_end(&mut self, serial: u32, cancelled: bool) {
        let event = GestureHoldEndEvent {
            serial: Serial::from(serial),
            time: time(),
            cancelled,
        };
        self.gesture_pointer().gesture_hold_end(&mut self.state, &event);
    }

    /// The pointer moves by (`dx`, `dy`) with a motion without acceleration of (`ux`, `uy`), at this time
    #[cfg(test)]
    pub(crate) fn relative_motion(
        &mut self,
        surface: u32,
        delta: (f64, f64),
        unaccelerated: (f64, f64),
        micros: u64,
    ) {
        use wayland_server::protocol::wl_surface::WlSurface;
        let surface = self.resource::<WlSurface>(surface);
        let event = RelativeMotionEvent {
            delta: delta.into(),
            delta_unaccel: unaccelerated.into(),
            time: InputTime::from_micros(micros),
        };
        self.gesture_pointer()
            .relative_motion(&mut self.state, Some((surface, (0.0, 0.0).into())), &event);
    }
}
