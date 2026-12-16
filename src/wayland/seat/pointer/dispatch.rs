// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The requests of the wl_pointer object

use super::*;

/// User data for pointer
#[derive(Debug)]
pub struct PointerUserData<D: SeatHandler> {
    pub(crate) arc: std::sync::Weak<PointerRc<D>>,
    pub(crate) client_scale: Arc<AtomicF64>,
}

impl<D> Dispatch2<WlPointer, D> for PointerUserData<D>
where
    D: SeatHandler,
    <D as SeatHandler>::PointerFocus: WaylandFocus,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &wayland_server::Client,
        pointer: &WlPointer,
        request: wl_pointer::Request,
        _dh: &DisplayHandle,
        _data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        match request {
            Request::SetCursor {
                serial,
                surface,
                hotspot_x,
                hotspot_y,
            } => {
                let handle = match self.arc.upgrade() {
                    Some(arc) => PointerHandle { arc },
                    None => return,
                };

                if !allow_setting_cursor(&handle, Serial(serial), &pointer.id()) {
                    return;
                }

                let cursor_image = match surface {
                    Some(surface) => {
                        // tolerate re-using the same surface
                        if compositor::give_role(&surface, CURSOR_IMAGE_ROLE).is_err()
                            && compositor::get_role(&surface) != Some(CURSOR_IMAGE_ROLE)
                        {
                            pointer.post_error(wl_pointer::Error::Role, "Given wl_surface has another role.");
                            return;
                        }

                        compositor::with_states(&surface, |states| {
                            states.data_map.insert_if_missing_threadsafe(|| {
                                Mutex::new(CursorImageAttributes {
                                    hotspot: (0, 0).into(),
                                })
                            });
                            let client_scale = pointer
                                .data::<PointerUserData<D>>()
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

                let seat = state
                    .seat_state()
                    .seats
                    .iter()
                    .find(|seat| seat.get_pointer().map(|h| h == handle).unwrap_or(false))
                    .cloned();

                if let Some(seat) = seat {
                    state.cursor_image(&seat, cursor_image)
                }
            }
            Request::Release => {
                // Our destructors already handle it
            }
            _ => unreachable!(),
        };
    }

    fn destroyed(&self, _state: &mut D, _: ClientId, pointer: &WlPointer) {
        if let Some(arc) = self.arc.upgrade() {
            arc.wl_pointer
                .known_pointers
                .lock()
                .unwrap()
                .retain(|p| p.id() != pointer.id());
        }
    }
}
