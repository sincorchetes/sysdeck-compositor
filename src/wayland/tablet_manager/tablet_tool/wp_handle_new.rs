// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Creating the protocol object of a tool

use super::*;

impl WpTabletToolHandle {
    pub(in crate::wayland::tablet_manager) fn new_instance<D>(
        &self,
        state: &mut D,
        client: &Client,
        dh: &DisplayHandle,
        seat: &ZwpTabletSeatV2,
        handle: TabletToolHandle<D>,
        desc: &TabletToolDescriptor,
    ) where
        D: Dispatch<ZwpTabletToolV2, TabletToolUserData<D>>,
        D: CompositorHandler,
        D: TabletSeatHandler,
        <D as TabletSeatHandler>::ToolFocus: WaylandFocus,
        D: 'static,
    {
        if !self.bound {
            return;
        }

        let client_scale = state.client_compositor_state(client).clone_client_scale();
        let Ok(wp_tool) = client.create_resource::<ZwpTabletToolV2, _, D>(
            dh,
            seat.version(),
            TabletToolUserData {
                handle: handle.downgrade(),
                seat_id: seat.id(),
                client_scale,
                in_proximity: AtomicBool::new(false),
                frame_owed: AtomicBool::new(false),
            },
        ) else {
            // The client went away in between: nobody to tell.
            return;
        };

        seat.tool_added(&wp_tool);

        wp_tool._type(desc.tool_type.into());

        let high: u32 = (desc.hardware_serial >> 32) as u32;
        let low: u32 = desc.hardware_serial as u32;
        wp_tool.hardware_serial(high, low);

        let high: u32 = (desc.hardware_id_wacom >> 32) as u32;
        let low: u32 = desc.hardware_id_wacom as u32;
        wp_tool.hardware_id_wacom(high, low);

        if desc.capabilities.contains(TabletToolCapabilities::PRESSURE) {
            wp_tool.capability(zwp_tablet_tool_v2::Capability::Pressure);
        }

        if desc.capabilities.contains(TabletToolCapabilities::DISTANCE) {
            wp_tool.capability(zwp_tablet_tool_v2::Capability::Distance);
        }

        if desc.capabilities.contains(TabletToolCapabilities::TILT) {
            wp_tool.capability(zwp_tablet_tool_v2::Capability::Tilt);
        }

        if desc.capabilities.contains(TabletToolCapabilities::SLIDER) {
            wp_tool.capability(zwp_tablet_tool_v2::Capability::Slider);
        }

        if desc.capabilities.contains(TabletToolCapabilities::ROTATION) {
            wp_tool.capability(zwp_tablet_tool_v2::Capability::Rotation);
        }

        if desc.capabilities.contains(TabletToolCapabilities::WHEEL) {
            wp_tool.capability(zwp_tablet_tool_v2::Capability::Wheel);
        }

        wp_tool.done();
        self.known_instances.lock().unwrap().push(wp_tool.downgrade());

        let guard = handle.arc.inner.lock().unwrap();
        if let Some((focus, _location)) = &guard.focus {
            if focus.same_client_as(&wp_tool.id()) {
                if let Some(surface) = focus.wl_surface() {
                    let last_proximity_in = *self.last_proximity_in.lock().unwrap();
                    let wp_tablet = guard.tablet.as_ref().and_then(|tablet| {
                        tablet.arc.wp_tablet.focused_tablet_for_seat(&surface, &seat.id())
                    });
                    if let (Some(serial), Some(wp_tablet)) = (last_proximity_in, wp_tablet) {
                        wp_tool.proximity_in(serial.into(), &wp_tablet, &surface);
                        mark_in_proximity::<D>(&wp_tool, true);

                        if let Some(serial) = *self.last_down.lock().unwrap() {
                            wp_tool.down(serial.into());
                        }

                        // TODO: send axis, motion, button.

                        let time = Clock::<Monotonic>::new().now().as_millis();
                        wp_tool.frame(time);
                    }
                }
            }
        }
    }
}
