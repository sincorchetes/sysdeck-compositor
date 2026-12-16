// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The handling of the events of a tool

use super::*;

impl<D: TabletSeatHandler + 'static> TabletToolInternal<D> {
    pub(super) fn in_proximity(&self) -> bool {
        self.tablet.is_some() && self.location.is_some()
    }

    pub(super) fn proximity_in(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &ProximityInEvent,
    ) {
        self.focus = focus;
        if let Some((focused, loc)) = self.focus.as_mut() {
            let location = event.location - *loc;
            let serial = event.serial;
            let time = event.time;

            focused.proximity_in(seat, data, descriptor, self.tablet.as_ref().unwrap(), serial);

            if let Some(axis) = event.axis.clone() {
                focused.axis(seat, data, descriptor, axis);
            }

            focused.motion(
                seat,
                data,
                descriptor,
                &MotionEvent {
                    location,
                    serial,
                    time,
                },
            );

            if self.tip_down {
                focused.down(seat, data, descriptor, &DownEvent { serial, time });
            }

            for button in self.pressed_buttons.iter() {
                focused.button(
                    seat,
                    data,
                    descriptor,
                    &ButtonEvent {
                        serial: event.serial,
                        button: *button,
                        state: ButtonState::Pressed,
                        time: event.time,
                    },
                );
            }
        }

        self.frame_pending = true;
    }

    pub(super) fn proximity_out(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        event: &ProximityOutEvent,
    ) {
        if let Some((focused, _)) = self.focus.take() {
            let time = event.time;

            for button in self.pressed_buttons.iter() {
                focused.button(
                    seat,
                    data,
                    descriptor,
                    &ButtonEvent {
                        serial: event.serial,
                        button: *button,
                        state: ButtonState::Released,
                        time,
                    },
                );
            }

            if self.tip_down {
                // Compat with other compositors, more on this in https://github.com/Smithay/smithay/pull/1851
                // tldr: Spec-wise there is no reason to send this, but some clients depend on this
                focused.axis(
                    seat,
                    data,
                    descriptor,
                    AxisFrame {
                        pressure: Some(0.0),
                        ..Default::default()
                    },
                );
                focused.up(
                    seat,
                    data,
                    descriptor,
                    &UpEvent {
                        serial: event.serial,
                        time,
                    },
                );
            }

            focused.proximity_out(seat, data, descriptor);

            // This should not happen, but in case a previous proximity_out wasn't acknowledged by a
            // frame, we need to send one now.
            if let Some(old_focus) = self.previous_focus.take_if(|f| f != &focused) {
                old_focus.frame(seat, data, descriptor, time);
            }

            self.previous_focus = Some(focused);
        }

        self.frame_pending = true;
    }

    pub(super) fn motion(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        self.location = Some(event.location);

        let Some((focused, loc)) = focus else {
            self.proximity_out(
                data,
                seat,
                descriptor,
                &ProximityOutEvent {
                    serial: event.serial,
                    time: event.time,
                },
            );
            return;
        };

        if self
            .focus
            .as_ref()
            .is_some_and(|(old_focused, _)| &focused == old_focused)
        {
            let event = MotionEvent {
                location: event.location - loc,
                serial: event.serial,
                time: event.time,
            };
            // We were on top of a target and remained on it.
            focused.motion(seat, data, descriptor, &event);
        } else {
            self.proximity_out(
                data,
                seat,
                descriptor,
                &ProximityOutEvent {
                    serial: event.serial,
                    time: event.time,
                },
            );

            // Compat with clients, more on this in https://github.com/Smithay/smithay/issues/2259
            // tldr: the old target's frame has to go out before proximity_in, otherwise a client
            // owning both targets gets proximity_out and proximity_in in the same frame. Taking it
            // here also keeps frame() from sending it a second time.
            if let Some(old_focus) = self.previous_focus.take() {
                old_focus.frame(seat, data, descriptor, event.time);
            }

            self.proximity_in(
                data,
                seat,
                descriptor,
                Some((focused, loc)),
                &ProximityInEvent {
                    location: event.location,
                    axis: None,
                    serial: event.serial,
                    time: event.time,
                },
            );
        }

        self.frame_pending = true;
    }

    pub(super) fn down(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        event: &DownEvent,
    ) {
        if let Some((focused, _)) = self.focus.as_mut() {
            focused.down(seat, data, descriptor, event);
        }

        self.tip_down = true;
        self.frame_pending = true;
    }

    pub(super) fn up(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        event: &UpEvent,
    ) {
        if self.tip_down {
            if let Some((focused, _)) = self.focus.as_mut() {
                // Compat with other compositors, more on this in https://github.com/Smithay/smithay/pull/1851
                // tldr: Spec-wise there is no reason to send this, but some clients depend on this
                focused.axis(
                    seat,
                    data,
                    descriptor,
                    AxisFrame {
                        pressure: Some(0.0),
                        ..Default::default()
                    },
                );
                focused.up(seat, data, descriptor, event);
            }
        }

        self.tip_down = false;
        self.frame_pending = true;
    }

    pub(super) fn button(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        event: &ButtonEvent,
    ) {
        if let Some((focused, _)) = self.focus.as_mut() {
            focused.button(seat, data, descriptor, event);
        }

        if matches!(event.state, ButtonState::Pressed) {
            self.pressed_buttons.push(event.button);
        } else {
            self.pressed_buttons.retain(|b| b != &event.button);
        }

        self.frame_pending = true;
    }

    pub(super) fn axis(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        frame: AxisFrame,
    ) {
        if let Some((focused, _)) = self.focus.as_mut() {
            focused.axis(seat, data, descriptor, frame);
        }

        self.frame_pending = true;
    }

    pub(super) fn frame(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        time: InputTime,
    ) {
        if self.frame_pending {
            if let Some((focused, _)) = self.focus.as_mut() {
                focused.frame(seat, data, descriptor, time);

                // We don't want to send the frame twice.
                self.previous_focus.take_if(|f| f == focused);
            }

            if let Some(focused) = self.previous_focus.take() {
                focused.frame(seat, data, descriptor, time);
            }
        }

        self.frame_pending = false;
    }
}
