// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Sending the events of a tool to its protocol objects

use super::*;

impl WpTabletToolHandle {
    pub(super) fn proximity_in<D: TabletSeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        tablet: &Tablet,
        serial: Serial,
    ) {
        *self.last_proximity_in.lock().unwrap() = Some(serial);

        self.for_each_focused_tool(surface, |wp_tool| {
            let Some(seat_id) = wp_tool.data::<TabletToolUserData<D>>().map(|data| &data.seat_id) else {
                return;
            };

            let Some(wp_tablet) = tablet.arc.wp_tablet.focused_tablet_for_seat(surface, seat_id) else {
                return;
            };

            wp_tool.proximity_in(serial.0, &wp_tablet, surface);
            mark_in_proximity::<D>(&wp_tool, true);
        });
    }

    pub(super) fn proximity_out<D: TabletSeatHandler + 'static>(&self, surface: &WlSurface) {
        self.for_each_tool_in_proximity::<D>(surface, |wp_tool| {
            wp_tool.proximity_out();
            mark_in_proximity::<D>(&wp_tool, false);
        });

        *self.last_proximity_in.lock().unwrap() = None;
    }

    pub(super) fn down<D: TabletSeatHandler + 'static>(&self, surface: &WlSurface, event: &DownEvent) {
        let serial = event.serial;
        *self.last_down.lock().unwrap() = Some(serial);

        self.for_each_tool_in_proximity::<D>(surface, |wp_tool| {
            wp_tool.down(serial.0);
        });
    }

    pub(super) fn up<D: TabletSeatHandler + 'static>(&self, surface: &WlSurface) {
        self.for_each_tool_in_proximity::<D>(surface, |wp_tool| {
            wp_tool.up();
        });

        *self.last_down.lock().unwrap() = None;
    }

    pub(super) fn motion<D: TabletSeatHandler + 'static>(&self, surface: &WlSurface, event: &MotionEvent) {
        self.for_each_tool_in_proximity::<D>(surface, |wp_tool| {
            let Some(client_scale) = wp_tool
                .data::<TabletToolUserData<D>>()
                .map(|data| data.client_scale.load(Ordering::Acquire))
            else {
                return;
            };

            let Point { x, y, .. } = event.location.to_client(client_scale);
            wp_tool.motion(x, y);
        })
    }

    pub(super) fn axis<D: TabletSeatHandler + 'static>(&self, surface: &WlSurface, frame: AxisFrame) {
        const NORMALIZE: f64 = 65535.0;
        fn normalize(value: f64) -> u32 {
            (value * NORMALIZE) as u32
        }

        self.for_each_tool_in_proximity::<D>(surface, |wp_tool| {
            let AxisFrame {
                pressure,
                distance,
                tilt,
                rotation,
                slider,
                wheel,
            } = frame;

            if let Some(pressure) = pressure.map(normalize) {
                wp_tool.pressure(pressure);
            }

            if let Some(distance) = distance.map(normalize) {
                wp_tool.distance(distance);
            }

            if let Some((tilt_x, tilt_y)) = tilt {
                wp_tool.tilt(tilt_x, tilt_y);
            }

            if let Some(degrees) = rotation {
                wp_tool.rotation(degrees);
            }

            if let Some(slider) = slider.map(|s| (s * NORMALIZE) as i32) {
                wp_tool.slider(slider);
            }

            if let Some((degrees, clicks)) = wheel {
                wp_tool.wheel(degrees, clicks);
            }
        });
    }

    pub(super) fn button<D: TabletSeatHandler + 'static>(&self, surface: &WlSurface, event: &ButtonEvent) {
        self.for_each_tool_in_proximity::<D>(surface, |wp_tool| {
            let ButtonEvent {
                serial,
                button,
                state,
                ..
            } = *event;
            wp_tool.button(serial.0, button, state.into());
        });
    }

    pub(super) fn frame<D: TabletSeatHandler + 'static>(&self, surface: &WlSurface, time: InputTime) {
        self.for_each_focused_tool(surface, |wp_tool| {
            let Some(data) = wp_tool.data::<TabletToolUserData<D>>() else {
                return;
            };
            // An instance that was just told `proximity_out` is no longer in proximity, and its
            // packet still has to end with a frame.
            let owed = data.frame_owed.swap(false, Ordering::AcqRel);
            if owed || data.in_proximity.load(Ordering::Acquire) {
                wp_tool.frame(time.millis());
            }
        });
    }

    /// The instances of the client of `surface` that were told the tool came into proximity
    pub(super) fn for_each_tool_in_proximity<D: TabletSeatHandler + 'static>(
        &self,
        surface: &WlSurface,
        mut f: impl FnMut(ZwpTabletToolV2),
    ) {
        self.for_each_focused_tool(surface, |wp_tool| {
            let told = wp_tool
                .data::<TabletToolUserData<D>>()
                .is_some_and(|data| data.in_proximity.load(Ordering::Acquire));
            if told {
                f(wp_tool);
            }
        });
    }

    pub(super) fn for_each_focused_tool(&self, surface: &WlSurface, mut f: impl FnMut(ZwpTabletToolV2)) {
        let inner = self.known_instances.lock().unwrap();

        for tool in &*inner {
            let Ok(tool) = tool.upgrade() else {
                continue;
            };

            if tool.id().same_client_as(&surface.id()) {
                f(tool.clone())
            }
        }
    }
}
