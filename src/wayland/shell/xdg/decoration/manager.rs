// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The `zxdg_decoration_manager_v1` global and its requests

use wayland_protocols::xdg::decoration::zv1::server::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, New, Resource};

use super::{
    destroy_state::DecorationDestroyStateMachine,
    hooks::{PostCommitHookInstalled, post_commit_hook},
    state::XdgDecorationHandler,
};
use crate::wayland::{
    Dispatch2, GlobalData, GlobalDispatch2, compositor,
    shell::xdg::{ToplevelSurface, XdgShellHandler, XdgShellSurfaceUserData},
};

/// Data associated with a XdgDecorationManager global.
#[allow(missing_debug_implementations)]
pub struct XdgDecorationManagerGlobalData {
    pub(super) filter: Box<dyn for<'c> Fn(&'c Client) -> bool + Send + Sync>,
}

impl<D> GlobalDispatch2<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1, D>
    for XdgDecorationManagerGlobalData
where
    D: Dispatch<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1, GlobalData>
        + Dispatch<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, ToplevelSurface>
        + XdgShellHandler
        + XdgDecorationHandler
        + 'static,
{
    fn bind(
        &self,
        _: &mut D,
        _: &DisplayHandle,
        _: &Client,
        resource: New<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }

    fn can_view(&self, client: &Client) -> bool {
        (self.filter)(client)
    }
}

impl<D> Dispatch2<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1, D> for GlobalData
where
    D: Dispatch<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, ToplevelSurface>
        + XdgShellHandler
        + XdgDecorationHandler
        + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _: &Client,
        resource: &zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
        request: zxdg_decoration_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        use self::zxdg_decoration_manager_v1::Request;

        match request {
            Request::GetToplevelDecoration { id, toplevel } => {
                let data = toplevel.data::<XdgShellSurfaceUserData>().unwrap();

                if !data.alive_tracker.alive() {
                    resource.post_error(
                        zxdg_toplevel_decoration_v1::Error::Orphaned,
                        "toplevel is already destroyed",
                    );
                    return;
                }

                let mut decoration_guard = data.decoration.lock().unwrap();

                if decoration_guard.is_some() {
                    resource.post_error(
                        zxdg_toplevel_decoration_v1::Error::AlreadyConstructed,
                        "toplevel decoration is already constructed",
                    );
                    return;
                }

                let toplevel = state.xdg_shell_state().get_toplevel(&toplevel).unwrap();
                let toplevel_decoration = data_init.init(id, toplevel.clone());

                *decoration_guard = Some(toplevel_decoration);
                drop(decoration_guard);

                let (recreated, install_hook) = compositor::with_states(toplevel.wl_surface(), |data| {
                    // Check for uncommitted destroy, if we got one it means we should inherit the
                    // state of the old decor object
                    let recreated =
                        DecorationDestroyStateMachine::is_destroy_waiting_for_commit(&data.cached_state);

                    DecorationDestroyStateMachine::set_idle(&data.cached_state);

                    let install_hook = data
                        .data_map
                        .insert_if_missing_threadsafe(|| PostCommitHookInstalled);
                    (recreated, install_hook)
                });

                if install_hook {
                    compositor::add_post_commit_hook(toplevel.wl_surface(), post_commit_hook::<D>);
                }

                if !recreated {
                    state.new_decoration(toplevel);
                }
            }

            Request::Destroy => {}

            _ => unreachable!(),
        }
    }
}
