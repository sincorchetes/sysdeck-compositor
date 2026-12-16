// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Commit hooks that apply the destruction of a decoration object

use wayland_protocols::xdg::decoration::zv1::server::{
    zxdg_toplevel_decoration_v1, zxdg_toplevel_decoration_v1::Mode,
};
use wayland_server::{DisplayHandle, protocol::wl_surface::WlSurface};

use super::{destroy_state::DecorationDestroyStateMachine, state::XdgDecorationHandler};
use crate::wayland::{
    compositor::{self, MultiCache},
    shell::xdg::{XdgShellHandler, XdgToplevelSurfaceRoleAttributes},
};

/// Marks a surface that already has [`post_commit_hook`] installed
pub(super) struct PostCommitHookInstalled;

pub(super) fn post_commit_hook<D>(state: &mut D, _dh: &DisplayHandle, surface: &WlSurface)
where
    D: XdgShellHandler + XdgDecorationHandler + 'static,
{
    let is_destroy_committed = compositor::with_states(surface, |states| {
        DecorationDestroyStateMachine::is_destroy_committed(&states.cached_state)
    });

    if !is_destroy_committed {
        return;
    }

    let toplevel = state
        .xdg_shell_state()
        .toplevel_surfaces()
        .iter()
        .find(|toplevel| toplevel.wl_surface() == surface)
        .cloned();
    if let Some(toplevel) = toplevel {
        state.decoration_destroyed(toplevel);
    }
}

/// Called by [`super::ToplevelSurface::pre_commit_hook`] to make the ordering more obvious
pub(in crate::wayland::shell::xdg) fn xdg_toplevel_pre_commit_hook(
    cached_state: &MultiCache,
    role: &mut XdgToplevelSurfaceRoleAttributes,
) {
    if !DecorationDestroyStateMachine::is_destroy_waiting_for_commit(cached_state) {
        return;
    }

    // Destroy is about to be committed so let's clean up the decoration state

    role.initial_decoration_configure_sent = false;

    if let Some(pending) = role.server_pending.as_mut() {
        pending.decoration_mode = None;
    }

    for configure in role.pending_configures.iter_mut() {
        configure.state.decoration_mode = None;
    }

    if let Some(configure) = role.last_acked.as_mut() {
        configure.state.decoration_mode = None;
    }
}

pub(in crate::wayland::shell::xdg) fn send_decoration_configure(
    id: &zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1,
    mode: Mode,
) {
    id.configure(mode)
}
