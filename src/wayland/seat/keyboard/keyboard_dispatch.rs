// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Dispatch of the `wl_keyboard` resource.

use super::*;

/// User data for keyboard
pub struct KeyboardUserData<D: SeatHandler> {
    pub(crate) arc: Weak<KbdRc<D>>,
}

impl<D: SeatHandler> fmt::Debug for KeyboardUserData<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyboardUserData")
            .field("arc", &self.arc)
            .finish()
    }
}

impl<D> Dispatch2<WlKeyboard, D> for KeyboardUserData<D>
where
    D: 'static,
    D: SeatHandler,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        _resource: &WlKeyboard,
        _request: wl_keyboard::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
    }

    fn destroyed(&self, _state: &mut D, _client_id: ClientId, keyboard: &WlKeyboard) {
        if let Some(arc) = self.arc.upgrade() {
            arc.known_kbds.lock().unwrap().retain(|k| k.id() != keyboard.id())
        }
    }
}
