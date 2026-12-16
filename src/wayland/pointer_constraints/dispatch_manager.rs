// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The manager global and its requests

use super::*;

impl<D> Dispatch2<ZwpPointerConstraintsV1, D> for GlobalData
where
    D: Dispatch<ZwpConfinedPointerV1, PointerConstraintUserData<D>>,
    D: Dispatch<ZwpLockedPointerV1, PointerConstraintUserData<D>>,
    D: SeatHandler,
    D: PointerConstraintsHandler,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &wayland_server::Client,
        pointer_constraints: &ZwpPointerConstraintsV1,
        request: zwp_pointer_constraints_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        match request {
            zwp_pointer_constraints_v1::Request::LockPointer {
                id,
                surface,
                pointer,
                region,
                lifetime,
            } => {
                let region = region.as_ref().map(compositor::get_region_attributes);
                let arc = pointer.data::<PointerUserData<D>>().unwrap().arc.clone();
                let handle = data_init.init(
                    id,
                    PointerConstraintUserData {
                        surface: surface.clone(),
                        arc: arc.clone(),
                    },
                );
                if let Some(arc) = arc.upgrade() {
                    let pointer = PointerHandle { arc };
                    add_constraint(
                        state,
                        pointer_constraints,
                        &surface,
                        &pointer,
                        PointerConstraint::locked(handle, lifetime, region),
                    );
                }
            }
            zwp_pointer_constraints_v1::Request::ConfinePointer {
                id,
                surface,
                pointer,
                region,
                lifetime,
            } => {
                let region = region.as_ref().map(compositor::get_region_attributes);
                let arc = pointer.data::<PointerUserData<D>>().unwrap().arc.clone();
                let handle = data_init.init(
                    id,
                    PointerConstraintUserData {
                        surface: surface.clone(),
                        arc: arc.clone(),
                    },
                );
                if let Some(arc) = arc.upgrade() {
                    let pointer = PointerHandle { arc };
                    add_constraint(
                        state,
                        pointer_constraints,
                        &surface,
                        &pointer,
                        PointerConstraint::confined(handle, lifetime, region),
                    );
                }
            }
            zwp_pointer_constraints_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}

impl<D> GlobalDispatch2<ZwpPointerConstraintsV1, D> for GlobalData
where
    D: Dispatch<ZwpPointerConstraintsV1, GlobalData> + SeatHandler + 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<ZwpPointerConstraintsV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}
