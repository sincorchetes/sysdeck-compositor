// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The wl_pointer objects of a client and their events

use super::*;

#[derive(Debug, Default)]
pub(crate) struct WlPointerHandle {
    pub(crate) last_enter: Mutex<Option<Serial>>,
    pub(super) known_pointers: Mutex<Vec<Weak<WlPointer>>>,
}

impl WlPointerHandle {
    pub(in crate::wayland::seat) fn new_pointer<D: SeatHandler + 'static>(&self, pointer: WlPointer)
    where
        <D as SeatHandler>::PointerFocus: WaylandFocus,
    {
        self.known_pointers.lock().unwrap().push(pointer.downgrade());

        let data = pointer.data::<PointerUserData<D>>().unwrap();
        if let Some(arc) = data.arc.upgrade() {
            let guard = arc.inner.lock().unwrap();
            if let Some((focus, location)) = &guard.focus {
                if focus.same_client_as(&pointer.id()) {
                    if let Some(surface) = focus.wl_surface() {
                        let serial = self.last_enter.lock().unwrap().unwrap();
                        let client_scale = data.client_scale.load(Ordering::Acquire);
                        let location = (guard.location - *location).to_client(client_scale);
                        pointer.enter(serial.into(), &surface, location.x, location.y);
                        if pointer.version() >= 5 {
                            pointer.frame();
                        }
                    }
                }
            }
        }
    }

    pub(super) fn enter<D: SeatHandler + 'static>(&self, surface: &WlSurface, event: &MotionEvent) {
        *self.last_enter.lock().unwrap() = Some(event.serial);

        self.for_each_focused_pointer(surface, |ptr| {
            let client_scale = ptr
                .data::<PointerUserData<D>>()
                .unwrap()
                .client_scale
                .load(Ordering::Acquire);
            let location = event.location.to_client(client_scale);
            ptr.enter(event.serial.into(), surface, location.x, location.y);
        })
    }

    pub(super) fn leave(&self, surface: &WlSurface, serial: Serial, _time: InputTime) {
        self.for_each_focused_pointer(surface, |ptr| {
            ptr.leave(serial.into(), surface);
            if ptr.version() >= 5 {
                ptr.frame();
            }
        });

        *self.last_enter.lock().unwrap() = None;
    }

    pub(super) fn motion<D: SeatHandler + 'static>(&self, surface: &WlSurface, event: &MotionEvent) {
        self.for_each_focused_pointer(surface, |ptr| {
            let client_scale = ptr
                .data::<PointerUserData<D>>()
                .unwrap()
                .client_scale
                .load(Ordering::Acquire);
            let location = event.location.to_client(client_scale);
            ptr.motion(event.time.millis(), location.x, location.y);
        })
    }

    pub(super) fn button(&self, surface: &WlSurface, event: &ButtonEvent) {
        self.for_each_focused_pointer(surface, |ptr| {
            ptr.button(
                event.serial.into(),
                event.time.millis(),
                event.button,
                event.state.into(),
            );
        })
    }

    pub(super) fn axis<D: SeatHandler + 'static>(&self, surface: &WlSurface, details: AxisFrame) {
        self.for_each_focused_pointer(surface, |ptr| {
            if ptr.version() >= 5 {
                // axis source
                if let Some(source) = details.source {
                    // WheelTilt was not supported before version 6
                    // The best we can do is replace it with Wheel
                    let source = if ptr.version() < 6 {
                        match source {
                            AxisSource::WheelTilt => AxisSource::Wheel,
                            other => other,
                        }
                    } else {
                        source
                    }
                    .into();
                    ptr.axis_source(source);
                }
                // axis discrete
                if let Some((x, y)) = details.v120 {
                    if ptr.version() >= 8 {
                        if x != 0 {
                            ptr.axis_value120(WlAxis::HorizontalScroll, x);
                        }
                        if y != 0 {
                            ptr.axis_value120(WlAxis::VerticalScroll, y);
                        }
                    } else {
                        compositor::with_states(surface, |states| {
                            let mut data = states
                                .data_map
                                .get_or_insert_threadsafe(Mutex::<V120UserData>::default)
                                .lock()
                                .unwrap();

                            data.x += x;
                            if data.x.abs() >= 120 {
                                ptr.axis_discrete(WlAxis::HorizontalScroll, data.x / 120);
                                data.x %= 120;
                            }

                            data.y += y;
                            if data.y.abs() >= 120 {
                                ptr.axis_discrete(WlAxis::VerticalScroll, data.y / 120);
                                data.y %= 120;
                            }
                        });
                    }
                }
                // stop
                if details.stop.0 {
                    ptr.axis_stop(details.time.millis(), WlAxis::HorizontalScroll);

                    compositor::with_states(surface, |states| {
                        if let Some(data) = states.data_map.get::<Mutex<V120UserData>>() {
                            data.lock().unwrap().x = 0;
                        }
                    });
                }
                if details.stop.1 {
                    ptr.axis_stop(details.time.millis(), WlAxis::VerticalScroll);

                    compositor::with_states(surface, |states| {
                        if let Some(data) = states.data_map.get::<Mutex<V120UserData>>() {
                            data.lock().unwrap().y = 0;
                        }
                    });
                }
            }
            // axis
            let client_scale = ptr
                .data::<PointerUserData<D>>()
                .unwrap()
                .client_scale
                .load(Ordering::Acquire);
            if details.axis.0 != 0.0 {
                if ptr.version() >= 9 {
                    ptr.axis_relative_direction(
                        WlAxis::HorizontalScroll,
                        details.relative_direction.0.into(),
                    );
                }
                ptr.axis(
                    details.time.millis(),
                    WlAxis::HorizontalScroll,
                    details.axis.0 * client_scale,
                );
            }
            if details.axis.1 != 0.0 {
                if ptr.version() >= 9 {
                    ptr.axis_relative_direction(WlAxis::VerticalScroll, details.relative_direction.1.into());
                }
                ptr.axis(
                    details.time.millis(),
                    WlAxis::VerticalScroll,
                    details.axis.1 * client_scale,
                );
            }
        })
    }

    pub(super) fn frame(&self, surface: &WlSurface) {
        self.for_each_focused_pointer(surface, |ptr| {
            if ptr.version() >= 5 {
                ptr.frame();
            }
        });
    }

    pub(super) fn for_each_focused_pointer(&self, surface: &WlSurface, mut f: impl FnMut(WlPointer)) {
        let inner = self.known_pointers.lock().unwrap();
        for ptr in &*inner {
            let Ok(ptr) = ptr.upgrade() else {
                continue;
            };

            if ptr.id().same_client_as(&surface.id()) {
                f(ptr.clone())
            }
        }
    }
}
