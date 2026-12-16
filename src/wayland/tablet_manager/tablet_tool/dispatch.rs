// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The requests of the tablet tool object

use super::*;

impl<D> Dispatch2<ZwpTabletToolV2, D> for TabletToolUserData<D>
where
    D: TabletSeatHandler,
    <D as TabletSeatHandler>::ToolFocus: WaylandFocus,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &wayland_server::Client,
        tool: &ZwpTabletToolV2,
        request: <ZwpTabletToolV2 as wayland_server::Resource>::Request,
        _dhandle: &wayland_server::DisplayHandle,
        _data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        let Some(handle) = self.handle.upgrade() else {
            return;
        };

        match request {
            zwp_tablet_tool_v2::Request::SetCursor {
                serial,
                surface,
                hotspot_x,
                hotspot_y,
            } => {
                if !allow_setting_cursor(&handle, Serial(serial), &tool.id()) {
                    return;
                }

                let cursor_image = match surface {
                    Some(surface) => {
                        if compositor::give_role(&surface, CURSOR_IMAGE_ROLE).is_err()
                            && compositor::get_role(&surface) != Some(CURSOR_IMAGE_ROLE)
                        {
                            tool.post_error(
                                zwp_tablet_tool_v2::Error::Role,
                                "Given wl_surface has another role.",
                            );
                            return;
                        }

                        compositor::with_states(&surface, |states| {
                            states.data_map.insert_if_missing_threadsafe(|| {
                                Mutex::new(CursorImageAttributes {
                                    hotspot: (0, 0).into(),
                                })
                            });

                            let client_scale = tool
                                .data::<TabletToolUserData<D>>()
                                .unwrap()
                                .client_scale
                                .load(Ordering::Acquire);

                            let hotspot = Point::<i32, ClientCoords>::from((hotspot_x, hotspot_y))
                                .to_f64()
                                .to_logical(client_scale)
                                .to_i32_round();

                            states
                                .data_map
                                .get::<Mutex<CursorImageAttributes>>()
                                .unwrap()
                                .lock()
                                .unwrap()
                                .hotspot = hotspot;
                        });

                        CursorImageStatus::Surface(surface)
                    }
                    None => CursorImageStatus::Hidden,
                };

                state.tablet_tool_image(handle.descriptor(), cursor_image);
            }
            zwp_tablet_tool_v2::Request::Destroy => {
                // Nothing to do
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(&self, _state: &mut D, _client: ClientId, tool: &ZwpTabletToolV2) {
        let Some(handle) = self.handle.upgrade() else {
            return;
        };

        handle
            .arc
            .wp_tablet_tool
            .known_instances
            .lock()
            .unwrap()
            .retain(|i| i.id() != tool.id())
    }
}
