// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Invalidation of the parent relationships.

use super::*;

pub(super) fn invalidate_all_relationships<D>(state: &mut D, handle: &XdgForeignHandle)
where
    D: XdgForeignHandler + XdgShellHandler,
{
    invalidate_relationship_for(state, handle, None);
}

pub(in crate::wayland::xdg_foreign) fn invalidate_relationship_for<D>(
    state: &mut D,
    handle: &XdgForeignHandle,
    invalidate_for: Option<&ZxdgImportedV2>,
) where
    D: XdgForeignHandler + XdgShellHandler,
{
    let Some((_, exported_state)) = state
        .xdg_foreign_state()
        .exported
        .iter_mut()
        .find(|(key, _)| key.as_str() == handle.as_str())
    else {
        return;
    };

    // Every child the export was given to, not only the last one: the others would keep a parent
    // that no longer exists.
    let (revoked, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut exported_state.requested_children)
        .into_iter()
        .partition(|(_, requested_by)| invalidate_for.is_none_or(|import| import == requested_by));
    exported_state.requested_children = kept;
    let exported_surface = exported_state.exported_surface.clone();

    let revoked: Vec<_> = revoked.into_iter().map(|(child, _)| child).collect();
    for child in clear_parent_of(&revoked, &exported_surface) {
        if let Some(toplevel) = state
            .xdg_shell_state()
            .toplevel_surfaces()
            .iter()
            .find(|toplevel| *toplevel.wl_surface() == child)
            .cloned()
        {
            XdgShellHandler::parent_changed(state, toplevel);
        }
    }
}

/// Takes `parent` away from the children that have it; returns the ones that did
///
/// A child whose surface is already gone has nothing to take away.
pub(super) fn clear_parent_of(
    children: &[wayland_server::protocol::wl_surface::WlSurface],
    parent: &wayland_server::protocol::wl_surface::WlSurface,
) -> Vec<wayland_server::protocol::wl_surface::WlSurface> {
    children
        .iter()
        .filter(|child| child.is_alive())
        .filter(|child| {
            compositor::with_states(child, |states| {
                let Some(data) = states.data_map.get::<XdgToplevelSurfaceData>() else {
                    return false;
                };
                let data = &mut *data.lock().unwrap();
                if data.parent.as_ref() == Some(parent) {
                    data.parent = None;
                    true
                } else {
                    false
                }
            })
        })
        .cloned()
        .collect()
}
