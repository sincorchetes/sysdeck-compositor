// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The pointer events that a pointer handle sends to its surfaces

use super::*;

impl<D: SeatHandler + 'static> PointerHandle<D> {
    /// Attempt to retrieve a [`PointerHandle`] from an existing resource
    ///
    /// May return `None` for a valid `WlPointer` that was created without
    /// the pointer capability, or if capability has since been removed.
    pub fn from_resource(pointer: &WlPointer) -> Option<Self> {
        Some(Self {
            arc: pointer.data::<PointerUserData<D>>()?.arc.upgrade()?,
        })
    }

    /// Return all raw [`WlPointer`] instances for a particular [`Client`]
    pub fn client_pointers<'a>(&'a self, client: &Client) -> impl Iterator<Item = WlPointer> + 'a {
        let guard = self.arc.wl_pointer.known_pointers.lock().unwrap();
        new_locked_obj_iter_from_vec(guard, client.id())
    }
}
