// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Dispatch of the `wl_seat` global and its resources.

use super::*;

/// User data for seat
pub struct SeatUserData<D: SeatHandler> {
    pub(super) arc: Weak<SeatRc<D>>,
    // Protocol states that `missing_capability` should be sent if capability is
    // not advertised, *or* previously advertised on seat.
    pub(super) sent_capabilities: AtomicU32,
}

impl<D: SeatHandler> fmt::Debug for SeatUserData<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SeatUserData").field("arc", &self.arc).finish()
    }
}

impl<D> Dispatch2<WlSeat, D> for SeatUserData<D>
where
    D: Dispatch<WlKeyboard, KeyboardUserData<D>>,
    D: Dispatch<WlPointer, PointerUserData<D>>,
    D: Dispatch<WlTouch, TouchUserData<D>>,
    D: SeatHandler,
    D: CompositorHandler,
    <D as SeatHandler>::PointerFocus: WaylandFocus,
    <D as SeatHandler>::KeyboardFocus: WaylandFocus,
    <D as SeatHandler>::TouchFocus: WaylandFocus,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        client: &wayland_server::Client,
        seat: &WlSeat,
        request: wl_seat::Request,
        _dh: &DisplayHandle,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        let sent_capabilities =
            wl_seat::Capability::from_bits_retain(self.sent_capabilities.load(Ordering::SeqCst));

        match request {
            wl_seat::Request::GetPointer { id } => {
                if !sent_capabilities.contains(wl_seat::Capability::Pointer) {
                    seat.post_error(wl_seat::Error::MissingCapability, "missing pointer capability");
                    return;
                }

                let ptr_handle = self
                    .arc
                    .upgrade()
                    .and_then(|arc| arc.inner.lock().unwrap().pointer.clone());

                let client_scale = state.client_compositor_state(client).clone_client_scale();
                let pointer = data_init.init(
                    id,
                    PointerUserData {
                        arc: ptr_handle
                            .as_ref()
                            .map_or_else(Weak::new, |h| Arc::downgrade(&h.arc)),
                        client_scale,
                    },
                );

                if let Some(ptr_handle) = &ptr_handle {
                    ptr_handle.arc.wl_pointer.new_pointer::<D>(pointer);
                } else {
                    // we should send a protocol error... but the protocol does not allow
                    // us, so this pointer will just remain inactive ¯\_(ツ)_/¯
                }
            }
            wl_seat::Request::GetKeyboard { id } => {
                if !sent_capabilities.contains(wl_seat::Capability::Keyboard) {
                    seat.post_error(wl_seat::Error::MissingCapability, "missing keyboard capability");
                    return;
                }

                let kbd_handle = self
                    .arc
                    .upgrade()
                    .and_then(|arc| arc.inner.lock().unwrap().keyboard.clone());

                let keyboard = data_init.init(
                    id,
                    KeyboardUserData {
                        arc: kbd_handle
                            .as_ref()
                            .map_or_else(Weak::new, |h| Arc::downgrade(&h.arc)),
                    },
                );

                if let Some(h) = &kbd_handle {
                    h.new_kbd(keyboard);
                } else {
                    // same as pointer, should error but cannot

                    // Protocol spec says this should be sent immediately on creation, so send
                    // for inert object.
                    if keyboard.version() >= 4 {
                        keyboard.repeat_info(0, 0);
                    }
                }
            }
            wl_seat::Request::GetTouch { id } => {
                if !sent_capabilities.contains(wl_seat::Capability::Touch) {
                    seat.post_error(wl_seat::Error::MissingCapability, "missing touch capability");
                    return;
                }

                let touch_handle = self
                    .arc
                    .upgrade()
                    .and_then(|arc| arc.inner.lock().unwrap().touch.clone());

                let client_scale = state.client_compositor_state(client).clone_client_scale();
                let touch = data_init.init(
                    id,
                    TouchUserData {
                        arc: touch_handle
                            .as_ref()
                            .map_or_else(Weak::new, |h| Arc::downgrade(&h.arc)),
                        client_scale,
                    },
                );

                if let Some(h) = &touch_handle {
                    h.new_touch(touch);
                } else {
                    // same as pointer, should error but cannot
                }
            }
            wl_seat::Request::Release => {
                // Our destructors already handle it
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(&self, _state: &mut D, _: ClientId, seat: &WlSeat) {
        if let Some(arc) = self.arc.upgrade() {
            arc.inner
                .lock()
                .unwrap()
                .known_seats
                .retain(|s| s.id() != seat.id());
        }
    }
}

impl<D> GlobalDispatch2<WlSeat, D> for SeatGlobalData<D>
where
    D: Dispatch<WlSeat, SeatUserData<D>>,
    D: Dispatch<WlKeyboard, KeyboardUserData<D>>,
    D: Dispatch<WlPointer, PointerUserData<D>>,
    D: Dispatch<WlTouch, TouchUserData<D>>,
    D: SeatHandler,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: New<WlSeat>,
        data_init: &mut DataInit<'_, D>,
    ) {
        let mut inner = self.arc.inner.lock().unwrap();

        let capabilities = inner.compute_caps();

        let data = SeatUserData {
            arc: Arc::downgrade(&self.arc),
            sent_capabilities: AtomicU32::new(u32::from(capabilities)),
        };

        let resource = data_init.init(resource, data);

        if resource.version() >= 2 {
            resource.name(self.arc.name.clone());
        }

        resource.capabilities(inner.compute_caps());
        inner.known_seats.push(resource.downgrade());
    }
}
