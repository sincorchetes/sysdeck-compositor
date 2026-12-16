// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Sending the events of a touch through its handle

use super::*;

impl<D: SeatHandler + 'static> TouchHandle<D> {
    /// Notify that a new touch point appeared
    ///
    /// You provide the location of the touch, in the form of:
    ///
    /// - The coordinates of the touch in the global compositor space
    /// - The surface on top of which the touch point is, and the coordinates of its
    ///   origin in the global compositor space (or `None` of the touch is not
    ///   on top of a client surface).
    pub fn down(
        &self,
        data: &mut D,
        focus: Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)>,
        event: &DownEvent,
    ) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.down(data, handle, focus, event);
        });
    }

    /// Notify that a touch point disappeared
    pub fn up(&self, data: &mut D, event: &UpEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.up(data, handle, event);
        });
    }

    /// Notify that a touch point has changed coordinates.
    ///
    /// You provide the location of the touch, in the form of:
    ///
    /// - The coordinates of the touch in the global compositor space
    /// - The surface on top of which the touch point is, and the coordinates of its
    ///   origin in the global compositor space (or `None` of the touch is not
    ///   on top of a client surface).
    ///
    /// **Note** that this will **not** update the focus of the touch point, the focus
    /// is only set on [`TouchHandle::down`]. The focus provided to this function
    /// can be used to find DnD targets during touch motion.
    pub fn motion(
        &self,
        data: &mut D,
        focus: Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.motion(data, handle, focus, event);
        });
    }

    /// Notify about the end of a set of events that logically belong together.
    ///
    /// This needs to be called after one or move calls to [`TouchHandle::down`] or [`TouchHandle::motion`]
    pub fn frame(&self, data: &mut D) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.frame(data, handle);
        });
    }

    /// Notify that the touch session has been cancelled.
    ///
    /// Use in case you decide the touch stream is a global gesture.
    /// This will remove all current focus targets, and no further events will be sent
    /// until a new touch point appears.
    pub fn cancel(&self, data: &mut D) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.cancel(data, handle);
        });
    }

    /// Notify that a touch point has changed its shape.
    pub fn shape(&self, data: &mut D, event: &ShapeEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.shape(data, handle, event);
        });
    }

    /// Notify that a touch point has changed its orientation.
    pub fn orientation(&self, data: &mut D, event: &OrientationEvent) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            grab.orientation(data, handle, event);
        });
    }

    pub(super) fn get_seat(&self, data: &mut D) -> Seat<D> {
        let seat_state = data.seat_state();
        seat_state
            .seats
            .iter()
            .find(|seat| seat.get_touch().map(|h| &h == self).unwrap_or(false))
            .cloned()
            .unwrap()
    }
}
