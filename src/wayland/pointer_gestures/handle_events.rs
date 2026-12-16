// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The events of the gesture objects of a pointer

use super::*;

impl WpPointerGesturePointerHandle {
    pub(super) fn new_swipe_gesture(&self, gesture: ZwpPointerGestureSwipeV1) {
        self.known_swipe_gestures.lock().unwrap().push(gesture);
    }

    pub(super) fn new_pinch_gesture(&self, gesture: ZwpPointerGesturePinchV1) {
        self.known_pinch_gestures.lock().unwrap().push(gesture);
    }

    pub(super) fn new_hold_gesture(&self, gesture: ZwpPointerGestureHoldV1) {
        self.known_hold_gestures.lock().unwrap().push(gesture);
    }

    pub(in crate::wayland) fn leave<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        serial: Serial,
        time: InputTime,
    ) {
        self.for_each_focused_swipe_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().take();
            if ongoing.is_some() {
                // Cancel the ongoing gesture.
                gesture.end(serial.into(), time.millis(), 1);
            }
        });
        self.for_each_focused_pinch_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().take();
            if ongoing.is_some() {
                // Cancel the ongoing gesture.
                gesture.end(serial.into(), time.millis(), 1);
            }
        });
        self.for_each_focused_hold_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().take();
            if ongoing.is_some() {
                // Cancel the ongoing gesture.
                gesture.end(serial.into(), time.millis(), 1);
            }
        });
    }

    pub(in crate::wayland) fn gesture_swipe_begin<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GestureSwipeBeginEvent,
    ) {
        self.for_each_focused_swipe_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().replace(surface.clone());
            if ongoing.is_some() {
                // Cancel an ongoing gesture for a different surface.
                gesture.end(event.serial.into(), event.time.millis(), 1);
            }
            gesture.begin(event.serial.into(), event.time.millis(), surface, event.fingers);
        });
    }

    pub(in crate::wayland) fn gesture_swipe_update<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GestureSwipeUpdateEvent,
    ) {
        self.for_each_focused_swipe_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let mut ongoing = data.in_progress_on.lock().unwrap();
            // Check that the ongoing gesture is for this surface.
            if ongoing.as_ref() == Some(surface) {
                let client_scale = data.client_scale.load(Ordering::Acquire);
                let delta = event.delta.to_client(client_scale);
                gesture.update(event.time.millis(), delta.x, delta.y);
            } else if ongoing.take().is_some() {
                // If it was for a different surface, cancel it.
                gesture.end(SERIAL_COUNTER.next_serial().into(), event.time.millis(), 1);
            }
        });
    }

    pub(in crate::wayland) fn gesture_swipe_end<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GestureSwipeEndEvent,
    ) {
        self.for_each_focused_swipe_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().take();
            // Check if the gesture was ongoing.
            if ongoing.is_some() {
                let cancelled = if ongoing.as_ref() == Some(surface) {
                    event.cancelled
                } else {
                    // If the gesture was ongoing for any other surface then cancel it.
                    true
                };
                gesture.end(event.serial.into(), event.time.millis(), cancelled.into());
            }
        });
    }

    pub(in crate::wayland) fn gesture_pinch_begin<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GesturePinchBeginEvent,
    ) {
        self.for_each_focused_pinch_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().replace(surface.clone());
            if ongoing.is_some() {
                // Cancel an ongoing gesture for a different surface.
                gesture.end(event.serial.into(), event.time.millis(), 1);
            }
            gesture.begin(event.serial.into(), event.time.millis(), surface, event.fingers);
        });
    }

    pub(in crate::wayland) fn gesture_pinch_update<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GesturePinchUpdateEvent,
    ) {
        self.for_each_focused_pinch_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let mut ongoing = data.in_progress_on.lock().unwrap();
            // Check that the ongoing gesture is for this surface.
            if ongoing.as_ref() == Some(surface) {
                let client_scale = data.client_scale.load(Ordering::Acquire);
                let delta = event.delta.to_client(client_scale);
                gesture.update(event.time.millis(), delta.x, delta.y, event.scale, event.rotation);
            } else if ongoing.take().is_some() {
                // If it was for a different surface, cancel it.
                gesture.end(SERIAL_COUNTER.next_serial().into(), event.time.millis(), 1);
            }
        });
    }

    pub(in crate::wayland) fn gesture_pinch_end<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GesturePinchEndEvent,
    ) {
        self.for_each_focused_pinch_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().take();
            // Check if the gesture was ongoing.
            if ongoing.is_some() {
                let cancelled = if ongoing.as_ref() == Some(surface) {
                    event.cancelled
                } else {
                    // If the gesture was ongoing for any other surface then cancel it.
                    true
                };
                gesture.end(event.serial.into(), event.time.millis(), cancelled.into());
            }
        });
    }

    pub(in crate::wayland) fn gesture_hold_begin<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GestureHoldBeginEvent,
    ) {
        self.for_each_focused_hold_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().replace(surface.clone());
            if ongoing.is_some() {
                // Cancel an ongoing gesture for a different surface.
                gesture.end(event.serial.into(), event.time.millis(), 1);
            }
            gesture.begin(event.serial.into(), event.time.millis(), surface, event.fingers);
        });
    }

    pub(in crate::wayland) fn gesture_hold_end<D: SeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        event: &GestureHoldEndEvent,
    ) {
        self.for_each_focused_hold_gesture(surface, |gesture| {
            let data = gesture.data::<PointerGestureUserData<D>>().unwrap();
            let ongoing = data.in_progress_on.lock().unwrap().take();
            // Check if the gesture was ongoing.
            if ongoing.is_some() {
                let cancelled = if ongoing.as_ref() == Some(surface) {
                    event.cancelled
                } else {
                    // If the gesture was ongoing for any other surface then cancel it.
                    true
                };
                gesture.end(event.serial.into(), event.time.millis(), cancelled.into());
            }
        });
    }

    pub(super) fn for_each_focused_swipe_gesture(
        &self,
        surface: &WlSurface,
        mut f: impl FnMut(ZwpPointerGestureSwipeV1),
    ) {
        let inner = self.known_swipe_gestures.lock().unwrap();
        for ptr in &*inner {
            if ptr.id().same_client_as(&surface.id()) {
                f(ptr.clone())
            }
        }
    }

    pub(super) fn for_each_focused_pinch_gesture(
        &self,
        surface: &WlSurface,
        mut f: impl FnMut(ZwpPointerGesturePinchV1),
    ) {
        let inner = self.known_pinch_gestures.lock().unwrap();
        for ptr in &*inner {
            if ptr.id().same_client_as(&surface.id()) {
                f(ptr.clone())
            }
        }
    }

    pub(super) fn for_each_focused_hold_gesture(
        &self,
        surface: &WlSurface,
        mut f: impl FnMut(ZwpPointerGestureHoldV1),
    ) {
        let inner = self.known_hold_gestures.lock().unwrap();
        for ptr in &*inner {
            if ptr.id().same_client_as(&surface.id()) {
                f(ptr.clone())
            }
        }
    }
}
