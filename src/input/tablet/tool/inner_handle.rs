// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The handle that a grab gets of the tool

use super::*;

/// This inner handle is accessed from inside a tablet tool grab logic, and directly sends event to
/// the client.
pub struct TabletToolInnerHandle<'a, D: TabletSeatHandler> {
    pub(super) inner: &'a Mutex<TabletToolInternal<D>>,
    pub(super) grab_op: GrabOp<dyn TabletToolGrab<D>>,
    pub(super) descriptor: &'a TabletToolDescriptor,
    pub(super) seat: &'a Seat<D>,
}

impl<D: TabletSeatHandler> fmt::Debug for TabletToolInnerHandle<'_, D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabletToolInnerHandle")
            .field("inner", &self.inner)
            .field("descriptor", &self.descriptor)
            .field("seat", &self.seat)
            .finish()
    }
}

impl<D: TabletSeatHandler + 'static> TabletToolInnerHandle<'_, D> {
    /// Change the current grab on this tool to the provided grab
    ///
    /// Overwrites any current grab.
    pub fn set_grab<G: TabletToolGrab<D> + 'static>(
        &mut self,
        handler: &mut dyn TabletToolGrab<D>,
        data: &mut D,
        time: InputTime,
        serial: Serial,
        focus: Focus,
        grab: G,
    ) {
        handler.unset(data);

        let mut inner = self.inner.lock().unwrap();
        if !inner.in_proximity() {
            tracing::warn!("set_grab called with an out of proximity tool.");
            return;
        }

        self.grab_op = GrabOp::Set(serial, Box::new(grab));

        inner.post_set_grab(data, self.seat, self.descriptor, time, serial, focus);
    }

    /// Remove any current grab on this tool, resetting it to the default behavior
    ///
    /// This will also restore the focus of the tool if `restore_focus` is true.
    pub fn unset_grab(
        &mut self,
        handler: &mut dyn TabletToolGrab<D>,
        data: &mut D,
        serial: Serial,
        time: InputTime,
        restore_focus: bool,
    ) {
        handler.unset(data);
        self.grab_op = GrabOp::Unset;
        self.inner.lock().unwrap().post_unset_grab(
            data,
            self.seat,
            self.descriptor,
            serial,
            time,
            restore_focus,
        );
    }

    /// Access the current focus of this pointer
    pub fn current_focus(&self) -> Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)> {
        self.inner.lock().unwrap().focus.clone()
    }

    /// Access the current location of this tablet tool in the global space
    pub fn current_location(&self) -> Point<f64, Logical> {
        self.inner.lock().unwrap().location.unwrap()
    }

    /// Access the current tablet this tool is hovering over.
    pub fn current_tablet(&self) -> Tablet {
        self.inner.lock().unwrap().tablet.clone().unwrap()
    }

    /// A list of the currently physically pressed buttons
    ///
    /// This still includes buttons that your grab have intercepted and not sent to the target.
    pub fn current_pressed(&self) -> Vec<u32> {
        self.inner.lock().unwrap().current_buttons.clone()
    }

    /// Notify that a tool entered proximity with a tablet.
    ///
    /// You provide the location of the tool in the form of:
    /// - The coordinates of the tool in the global compositor space
    /// - The surface on top of which the tool is, and the coordinates of its origin in the global
    ///   compositor space (or `None` if the tool is not over a client surface).
    ///
    /// This will internally generate the following event to the client object, if any:
    /// - ProximityIn
    /// - Axis, if an axis frame is available
    /// - Motion
    pub fn proximity_in(
        &mut self,
        data: &mut D,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &ProximityInEvent,
    ) {
        self.inner
            .lock()
            .unwrap()
            .proximity_in(data, self.seat, self.descriptor, focus, event);
    }

    /// Notify that a tool left physical proximity with a tablet.
    ///
    /// This will internally generate the following events:
    /// - Button release, for any pressed button
    /// - Up, if the tool tip was down
    /// - ProximityOut
    pub fn proximity_out(&mut self, data: &mut D, event: &ProximityOutEvent) {
        self.inner
            .lock()
            .unwrap()
            .proximity_out(data, self.seat, self.descriptor, event);
    }

    /// Notify that a tool moved above a tablet.
    ///
    /// You provide the new location of the tool, in the form of:
    /// - The coordinates of the tool in the global compositor space
    /// - The target on top of which the tool is, and the coordinates of its origin in the global
    ///   compositor space (or `None` if the tool is not above a client's target.).
    ///
    /// This will internally take care of notifying the appropriate client objects of
    /// proximity_in/motion/proximity_out events.
    pub fn motion(
        &mut self,
        data: &mut D,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        self.inner
            .lock()
            .unwrap()
            .motion(data, self.seat, self.descriptor, focus, event);
    }

    /// Notify that a tool start touching the tablet surface.
    ///
    /// This will internally send the appropriate down event to the client objects matching the
    /// currently focused target.
    pub fn down(&mut self, data: &mut D, event: &DownEvent) {
        self.inner
            .lock()
            .unwrap()
            .down(data, self.seat, self.descriptor, event);
    }

    /// Notify that a tool sopped touching the tablet surface.
    ///
    /// This will internally send the appropriate up event to the client objects matching the
    /// currently focused target.
    pub fn up(&mut self, data: &mut D, event: &UpEvent) {
        self.inner
            .lock()
            .unwrap()
            .up(data, self.seat, self.descriptor, event);
    }

    /// Notify that a button state changed.
    ///
    /// This will internally send the appropriate button event to the client objects matching with
    /// the currently focused target.
    pub fn button(&mut self, data: &mut D, event: &ButtonEvent) {
        self.inner
            .lock()
            .unwrap()
            .button(data, self.seat, self.descriptor, event);
    }

    /// Start an axis frame
    ///
    /// A single frame will group multiple axis events as if they happened in the same instance.
    pub fn axis(&mut self, data: &mut D, frame: AxisFrame) {
        self.inner
            .lock()
            .unwrap()
            .axis(data, self.seat, self.descriptor, frame);
    }

    /// End of a tool frame.
    ///
    /// A frame groups associated events. This terminates the frame.
    pub fn frame(&mut self, data: &mut D, time: InputTime) {
        self.inner
            .lock()
            .unwrap()
            .frame(data, self.seat, self.descriptor, time);
    }

    /// Return the tablet tool descriptor.
    pub fn descriptor(&self) -> &TabletToolDescriptor {
        self.descriptor
    }

    pub(super) fn proximity_out_impl(
        &mut self,
        data: &mut D,
        event: &ProximityOutEvent,
        grab: &mut dyn TabletToolGrab<D>,
    ) {
        grab.proximity_out(data, self, event);

        let mut inner = self.inner.lock().unwrap();
        // Now, reset everything so we don't get stale data later.
        inner.tip_down = false;
        inner.pressed_buttons.clear();
        inner.current_buttons.clear();
        inner.focus = None;
        inner.pending_focus = None;
        // We don't reset last_focus just yet as it's needed for the frame event.
        inner.tablet = None;
        inner.location = None;
    }
}
