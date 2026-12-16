// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The pointer events that a surface receives

use super::*;

impl<D> PointerTarget<D> for WlSurface
where
    D: SeatHandler,
    D: PointerConstraintsHandler,
    D: 'static,
{
    fn enter(&self, seat: &Seat<D>, _data: &mut D, event: &MotionEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wl_pointer.enter::<D>(self, event);
        }
    }

    fn leave(&self, seat: &Seat<D>, data: &mut D, serial: Serial, time: InputTime) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wp_pointer_gestures.leave::<D>(self, serial, time);
            pointer.arc.wl_pointer.leave(self, serial, time);

            if let Some(region) = with_pointer_constraint(self, &pointer, |constraint| {
                if let Some(constraint) = constraint {
                    if constraint.is_active() {
                        let region = constraint.region().cloned();
                        constraint.deactivate();
                        Some(region)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }) {
                data.remove_constraint(self, &pointer, ConstraintRemove::PointerLeave(region));
            }
        }

        compositor::with_states(self, |states| {
            if let Some(data) = states.data_map.get::<Mutex<V120UserData>>() {
                *data.lock().unwrap() = Default::default();
            }
        });
    }

    fn motion(&self, seat: &Seat<D>, _data: &mut D, event: &MotionEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wl_pointer.motion::<D>(self, event);
        }
    }

    fn relative_motion(&self, seat: &Seat<D>, _data: &mut D, event: &RelativeMotionEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wp_relative.relative_motion::<D>(self, event);
        }
    }

    fn button(&self, seat: &Seat<D>, _data: &mut D, event: &ButtonEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wl_pointer.button(self, event);
        }
    }

    fn axis(&self, seat: &Seat<D>, _data: &mut D, details: AxisFrame) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wl_pointer.axis::<D>(self, details);
        }
    }

    fn frame(&self, seat: &Seat<D>, _data: &mut D) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wl_pointer.frame(self);
        }
    }

    fn gesture_swipe_begin(&self, seat: &Seat<D>, _data: &mut D, event: &GestureSwipeBeginEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer
                .arc
                .wp_pointer_gestures
                .gesture_swipe_begin::<D>(self, event);
        }
    }

    fn gesture_swipe_update(&self, seat: &Seat<D>, _data: &mut D, event: &GestureSwipeUpdateEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer
                .arc
                .wp_pointer_gestures
                .gesture_swipe_update::<D>(self, event);
        }
    }

    fn gesture_swipe_end(&self, seat: &Seat<D>, _data: &mut D, event: &GestureSwipeEndEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer
                .arc
                .wp_pointer_gestures
                .gesture_swipe_end::<D>(self, event);
        }
    }

    fn gesture_pinch_begin(&self, seat: &Seat<D>, _data: &mut D, event: &GesturePinchBeginEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer
                .arc
                .wp_pointer_gestures
                .gesture_pinch_begin::<D>(self, event);
        }
    }

    fn gesture_pinch_update(&self, seat: &Seat<D>, _data: &mut D, event: &GesturePinchUpdateEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer
                .arc
                .wp_pointer_gestures
                .gesture_pinch_update::<D>(self, event);
        }
    }

    fn gesture_pinch_end(&self, seat: &Seat<D>, _data: &mut D, event: &GesturePinchEndEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer
                .arc
                .wp_pointer_gestures
                .gesture_pinch_end::<D>(self, event);
        }
    }

    fn gesture_hold_begin(&self, seat: &Seat<D>, _data: &mut D, event: &GestureHoldBeginEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer
                .arc
                .wp_pointer_gestures
                .gesture_hold_begin::<D>(self, event);
        }
    }

    fn gesture_hold_end(&self, seat: &Seat<D>, _data: &mut D, event: &GestureHoldEndEvent) {
        if let Some(pointer) = seat.get_pointer() {
            pointer.arc.wp_pointer_gestures.gesture_hold_end::<D>(self, event);
        }
    }
}
