// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The requests of the confined and locked pointer objects

use super::*;

impl<D> Dispatch2<ZwpConfinedPointerV1, D> for PointerConstraintUserData<D>
where
    D: SeatHandler,
    D: PointerConstraintsHandler,
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        confined_pointer: &ZwpConfinedPointerV1,
        request: zwp_confined_pointer_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        let Some(pointer) = &self.arc.upgrade().map(|arc| PointerHandle { arc }) else {
            return;
        };

        match request {
            zwp_confined_pointer_v1::Request::SetRegion { region } => {
                set_region(&self.surface, pointer, &confined_pointer.id(), region.as_ref());
            }
            zwp_confined_pointer_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        resource: &ZwpConfinedPointerV1,
    ) {
        let Some(pointer) = &self.arc.upgrade().map(|arc| PointerHandle { arc }) else {
            return;
        };

        remove_constraint(state, &self.surface, pointer, &resource.id());
    }
}

impl<D> Dispatch2<ZwpLockedPointerV1, D> for PointerConstraintUserData<D>
where
    D: SeatHandler,
    D: PointerConstraintsHandler,
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        locked_pointer: &ZwpLockedPointerV1,
        request: zwp_locked_pointer_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        let Some(pointer) = &self.arc.upgrade().map(|arc| PointerHandle { arc }) else {
            return;
        };

        match request {
            zwp_locked_pointer_v1::Request::SetCursorPositionHint { surface_x, surface_y } => {
                set_cursor_position_hint(
                    &self.surface,
                    pointer,
                    &locked_pointer.id(),
                    (surface_x, surface_y).into(),
                );
            }
            zwp_locked_pointer_v1::Request::SetRegion { region } => {
                set_region(&self.surface, pointer, &locked_pointer.id(), region.as_ref());
            }
            zwp_locked_pointer_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        resource: &ZwpLockedPointerV1,
    ) {
        let Some(pointer) = &self.arc.upgrade().map(|arc| PointerHandle { arc }) else {
            return;
        };

        remove_constraint(state, &self.surface, pointer, &resource.id());
    }
}
