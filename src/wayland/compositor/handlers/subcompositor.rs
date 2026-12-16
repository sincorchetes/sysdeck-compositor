// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The wl_subcompositor global and its requests

use super::*;

/*
 * wl_subcompositor
 */

impl<D> GlobalDispatch2<WlSubcompositor, D> for GlobalData
where
    D: Dispatch<WlSubcompositor, GlobalData>,
    D: Dispatch<WlSubsurface, SubsurfaceUserData>,
    D: CompositorHandler,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: New<WlSubcompositor>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}

impl<D> Dispatch2<WlSubcompositor, D> for GlobalData
where
    D: Dispatch<WlSubsurface, SubsurfaceUserData>,
    D: CompositorHandler,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &wayland_server::Client,
        subcompositor: &WlSubcompositor,
        request: wl_subcompositor::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wl_subcompositor::Request::GetSubsurface { id, surface, parent } => {
                match PrivateSurfaceData::set_parent(&surface, &parent) {
                    Ok(()) => {}
                    Err(SetParentError::AlreadyHasRole) => {
                        subcompositor
                            .post_error(wl_subcompositor::Error::BadSurface, "Surface already has a role.");
                        return;
                    }
                    Err(SetParentError::TooDeep) => {
                        subcompositor.post_error(
                            wl_subcompositor::Error::BadParent,
                            "The tree of subsurfaces would be too deep.",
                        );
                        return;
                    }
                }

                data_init.init(
                    id,
                    SubsurfaceUserData {
                        surface: surface.clone(),
                    },
                );

                crate::wayland::compositor::with_states(&surface, |states| {
                    states.data_map.insert_if_missing_threadsafe(SubsurfaceState::new)
                });

                state.new_subsurface(&surface, &parent);
            }
            wl_subcompositor::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}
