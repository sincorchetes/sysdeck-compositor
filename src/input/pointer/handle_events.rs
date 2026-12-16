// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Sending the events of a pointer through its handle

use super::*;

impl<D: SeatHandler + 'static> PointerHandle<D> {
    /// Notify that the pointer moved
    ///
    /// You provide the new location of the pointer, in the form of:
    ///
    /// - The coordinates of the pointer in the global compositor space
    /// - The surface on top of which the cursor is, and the coordinates of its
    ///   origin in the global compositor space (or `None` of the pointer is not
    ///   on top of a client surface).
    ///
    /// This will internally take care of notifying the appropriate client objects
    /// of enter/motion/leave events.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data, focus), fields(focus = ?focus.as_ref().map(|(_, loc)| ("...", loc))))]
    pub fn motion(
        &self,
        data: &mut D,
        focus: Option<(<D as SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            handle.inner.lock().unwrap().pending_focus.clone_from(&focus);
            grab.motion(data, handle, focus, event);
        });
    }

    /// Notify about relative pointer motion
    ///
    /// This will internally send the appropriate button event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the relative pointer protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data, focus), fields(focus = ?focus.as_ref().map(|(_, loc)| ("...", loc))))]
    pub fn relative_motion(
        &self,
        data: &mut D,
        focus: Option<(<D as SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            handle.inner.lock().unwrap().pending_focus.clone_from(&focus);
            grab.relative_motion(data, handle, focus, event);
        });
    }

    /// Notify that a button was pressed
    ///
    /// This will internally send the appropriate button event to the client
    /// objects matching with the currently focused surface.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn button(&self, data: &mut D, event: &ButtonEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            match event.state {
                ButtonState::Pressed => {
                    handle.inner.lock().unwrap().pressed_buttons.push(event.button);
                }
                ButtonState::Released => {
                    handle
                        .inner
                        .lock()
                        .unwrap()
                        .pressed_buttons
                        .retain(|b| *b != event.button);
                }
            }
            grab.button(data, handle, event);
        });
    }

    /// Start an axis frame
    ///
    /// A single frame will group multiple scroll events as if they happened in the same instance.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn axis(&self, data: &mut D, details: AxisFrame) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.axis(data, handle, details);
        });
    }

    /// End of a pointer frame
    ///
    /// A frame groups associated events. This terminates the frame.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn frame(&self, data: &mut D) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.frame(data, handle);
        });
    }

    /// Notify about swipe gesture begin
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_swipe_begin(&self, data: &mut D, event: &GestureSwipeBeginEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_swipe_begin(data, handle, event);
        });
    }

    /// Notify about swipe gesture update
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_swipe_update(&self, data: &mut D, event: &GestureSwipeUpdateEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_swipe_update(data, handle, event);
        });
    }

    /// Notify about swipe gesture end
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_swipe_end(&self, data: &mut D, event: &GestureSwipeEndEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_swipe_end(data, handle, event);
        });
    }

    /// Notify about pinch gesture begin
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_pinch_begin(&self, data: &mut D, event: &GesturePinchBeginEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_pinch_begin(data, handle, event);
        });
    }

    /// Notify about pinch gesture update
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_pinch_update(&self, data: &mut D, event: &GesturePinchUpdateEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_pinch_update(data, handle, event);
        });
    }

    /// Notify about pinch gesture end
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_pinch_end(&self, data: &mut D, event: &GesturePinchEndEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_pinch_end(data, handle, event);
        });
    }

    /// Notify about hold gesture begin
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_hold_begin(&self, data: &mut D, event: &GestureHoldBeginEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_hold_begin(data, handle, event);
        });
    }

    /// Notify about hold gesture end
    ///
    /// This will internally send the appropriate event to the client
    /// objects matching with the currently focused surface, if the client uses
    /// the pointer gestures protocol.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data))]
    pub fn gesture_hold_end(&self, data: &mut D, event: &GestureHoldEndEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.gesture_hold_end(data, handle, event);
        });
    }
}
