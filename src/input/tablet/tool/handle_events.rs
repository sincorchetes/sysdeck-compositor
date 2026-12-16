// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Sending the events of a tool through its handle

use super::*;

impl<D: TabletSeatHandler + 'static> TabletToolHandle<D> {
    /// Notify that a tool entered physical proximity with a tablet.
    ///
    /// You must invoke this method before any other events. Failing to do so will make the
    /// compositor ignore all other calls.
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
    /// - Button press, if any button were held down.
    ///
    /// The [`Tablet`] will be stored until a call to `TabletToolHandle::proximity_out``.
    ///
    /// If this event is invoked while the tool is already in proximity with a tablet, a synthetic
    /// ProximityOut will be generated to reset the instance to a sane state.
    pub fn proximity_in(
        &self,
        data: &mut D,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        tablet: Tablet,
        event: &ProximityInEvent,
    ) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            // The lock is not held across the proximity out: it takes the same lock, which is not
            // re-entrant, and so do the grab methods it calls.
            let already_in_proximity = handle.inner.lock().unwrap().in_proximity();
            if already_in_proximity {
                tracing::warn!(
                    "proximity_in was called, but the tool is already in proximity with a tablet."
                );
                handle.proximity_out_impl(
                    data,
                    &ProximityOutEvent {
                        serial: event.serial,
                        time: event.time,
                    },
                    grab,
                );
            }

            let mut inner = handle.inner.lock().unwrap();
            inner.tablet = Some(tablet);
            inner.location = Some(event.location);
            inner.pending_focus.clone_from(&focus);

            drop(inner);
            grab.proximity_in(data, handle, focus, event);
        });
    }

    /// Notify that a tool left physical proximity with a tablet.
    ///
    /// This will internally generate the following events:
    /// - Button release, for any pressed button
    /// - Up, if the tool tip was down
    /// - ProximityOut
    pub fn proximity_out(&self, data: &mut D, event: &ProximityOutEvent) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            if !handle.inner.lock().unwrap().in_proximity() {
                tracing::warn!("proximity_out was called, but the tool hasn't entered tablet proximity.");
                return;
            }

            handle.proximity_out_impl(data, event, grab);
        });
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
        &self,
        data: &mut D,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            let mut inner = handle.inner.lock().unwrap();

            if !inner.in_proximity() {
                tracing::warn!("motion was called, but the tool hasn't entered tablet proximity.");
                return;
            }

            inner.pending_focus.clone_from(&focus);

            drop(inner);
            grab.motion(data, handle, focus, event);
        });
    }

    /// Notify that a tool start touching the tablet surface.
    ///
    /// This will internally send the appropriate down event to the client objects matching the
    /// currently focused target.
    pub fn down(&self, data: &mut D, event: &DownEvent) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            if !handle.inner.lock().unwrap().in_proximity() {
                tracing::warn!("down was called, but the tool hasn't entered tablet proximity.");
                return;
            }

            grab.down(data, handle, event);
        });
    }

    /// Notify that a tool sopped touching the tablet surface.
    ///
    /// This will internally send the appropriate up event to the client objects matching the
    /// currently focused target.
    pub fn up(&self, data: &mut D, event: &UpEvent) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            if !handle.inner.lock().unwrap().in_proximity() {
                tracing::warn!("up was called, but the tool hasn't entered tablet proximity.");
                return;
            }

            grab.up(data, handle, event);
        });
    }

    /// Notify that a button state changed.
    ///
    /// This will internally send the appropriate button event to the client objects matching with
    /// the currently focused target.
    pub fn button(&self, data: &mut D, event: &ButtonEvent) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            let mut inner = handle.inner.lock().unwrap();

            if !inner.in_proximity() {
                tracing::warn!("button was called, but the tool hasn't entered tablet proximity.");
                return;
            }

            if matches!(event.state, ButtonState::Pressed) {
                inner.current_buttons.push(event.button);
            } else {
                inner.current_buttons.retain(|b| *b != event.button);
            }

            drop(inner);
            grab.button(data, handle, event);
        });
    }

    /// Start an axis frame
    ///
    /// A single frame will group multiple axis events as if they happened in the same instance.
    pub fn axis(&self, data: &mut D, frame: AxisFrame) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            if !handle.inner.lock().unwrap().in_proximity() {
                tracing::warn!("axis was called, but the tool hasn't entered tablet proximity.");
                return;
            }

            grab.axis(data, handle, frame);
        });
    }

    /// End of a tool frame.
    ///
    /// A frame groups associated events. This terminates the frame.
    pub fn frame(&self, data: &mut D, time: InputTime) {
        self.run_grab_with_inner_handle(data, &self.arc.descriptor, |data, handle, grab| {
            let inner = handle.inner.lock().unwrap();

            if !inner.in_proximity() && !inner.frame_pending {
                tracing::warn!("frame was called, but the tool hasn't entered tablet proximity.");
                return;
            }

            // If we don't have a pending frame, skip.
            if !inner.frame_pending {
                return;
            }

            drop(inner);
            grab.frame(data, handle, time);
        });
    }

    /// Access the current location of this tablet tool in the global space
    ///
    /// This function will return None if the tool isn't above any tablet.
    pub fn current_location(&self) -> Option<Point<f64, Logical>> {
        self.arc.inner.lock().unwrap().location
    }

    /// Access the current tablet this tool is hovering over.
    ///
    /// This function will return None if the tool isn't above any tablet.
    pub fn current_tablet(&self) -> Option<Tablet> {
        self.arc.inner.lock().unwrap().tablet.clone()
    }

    /// Return the tablet tool descriptor.
    pub fn descriptor(&self) -> &TabletToolDescriptor {
        &self.arc.descriptor
    }

    pub(super) fn get_seat(&self, data: &mut D) -> Seat<D> {
        let seat_state = data.seat_state();
        seat_state
            .seats
            .iter()
            .find(|seat| {
                let Some(tablet_seat) = seat.user_data().get::<TabletSeat<D>>() else {
                    return false;
                };

                tablet_seat.get_tool(&self.arc.descriptor).as_ref() == Some(self)
            })
            .cloned()
            .unwrap()
    }
}
