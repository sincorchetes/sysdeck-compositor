// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The `zxdg_toplevel_decoration_v1` requests

use wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1;
use wayland_server::{Client, DataInit, DisplayHandle, Resource, WEnum};

use super::{destroy_state::DecorationDestroyStateMachine, state::XdgDecorationHandler};
use crate::wayland::{
    Dispatch2, compositor,
    shell::xdg::{ToplevelSurface, XdgShellSurfaceUserData},
};

impl<D> Dispatch2<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, D> for ToplevelSurface
where
    D: XdgDecorationHandler,
{
    fn request(
        &self,
        state: &mut D,
        _: &Client,
        resource: &zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1,
        request: zxdg_toplevel_decoration_v1::Request,
        _dh: &DisplayHandle,
        _: &mut DataInit<'_, D>,
    ) {
        use self::zxdg_toplevel_decoration_v1::{Error, Request};

        match request {
            Request::SetMode { mode } => {
                if let WEnum::Value(mode) = mode {
                    state.request_mode(self.clone(), mode);
                } else {
                    resource.post_error(Error::InvalidMode, "invalid decoration mode");
                }
            }

            Request::UnsetMode => {
                state.unset_mode(self.clone());
            }

            Request::Destroy => {
                if let Some(data) = self.xdg_toplevel().data::<XdgShellSurfaceUserData>() {
                    data.decoration.lock().unwrap().take();
                }

                compositor::with_states(self.wl_surface(), |data| {
                    DecorationDestroyStateMachine::set_destroy_waiting_for_commit(&data.cached_state);
                });
            }

            _ => unreachable!(),
        }
    }
}
