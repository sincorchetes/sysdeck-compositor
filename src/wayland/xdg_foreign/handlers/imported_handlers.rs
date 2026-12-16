// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Handlers of the imported objects and the parent assignment.

use super::*;

/// What `zxdg_imported_v2.set_parent_of` did to the surface it was asked about
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ParentAssignment {
    /// The surface is not an xdg_toplevel; nothing was done
    NotAToplevel,
    /// The parent would be the surface itself or one of its descendants
    Invalid,
    /// The parent was set; `changed` says if it was a different one than before
    Set { changed: bool },
}

/// Makes `parent` the parent of the toplevel `child`
pub(super) fn assign_parent(
    child: &wayland_server::protocol::wl_surface::WlSurface,
    parent: &wayland_server::protocol::wl_surface::WlSurface,
) -> ParentAssignment {
    if compositor::with_states(child, |states| {
        states.data_map.get::<XdgToplevelSurfaceData>().is_none()
    }) {
        return ParentAssignment::NotAToplevel;
    }

    // `is_valid_parent` locks the states of the surfaces it looks at, `child` among them when the client
    // asks for a surface to be its own parent: it must not run inside `with_states` of `child`, the
    // lock is not re-entrant and the compositor would hang.
    if !is_valid_parent(child, parent) {
        return ParentAssignment::Invalid;
    }

    compositor::with_states(child, |states| {
        let mut role = states
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .expect("checked above")
            .lock()
            .unwrap();
        let changed = role.parent.as_ref() != Some(parent);
        role.parent = Some(parent.clone());
        ParentAssignment::Set { changed }
    })
}

impl<D> Dispatch2<ZxdgImportedV2, D> for XdgImportedUserData
where
    D: XdgForeignHandler + XdgShellHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        resource: &ZxdgImportedV2,
        request: zxdg_imported_v2::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zxdg_imported_v2::Request::SetParentOf { surface: child } => {
                if let Some((_, exported_state)) = state
                    .xdg_foreign_state()
                    .exported
                    .iter_mut()
                    .find(|(key, _)| key.as_str() == self.handle.as_str())
                {
                    let parent = &exported_state.exported_surface;

                    let changed = match assign_parent(&child, parent) {
                        ParentAssignment::Invalid => {
                            resource.post_error(
                                zxdg_imported_v2::Error::InvalidSurface,
                                "invalid parent relationship",
                            );
                            return;
                        }
                        ParentAssignment::NotAToplevel => false,
                        ParentAssignment::Set { changed } => changed,
                    };

                    exported_state
                        .requested_children
                        .retain(|(known, _)| *known != child);
                    exported_state
                        .requested_children
                        .push((child.clone(), resource.clone()));

                    if changed {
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
            }
            zxdg_imported_v2::Request::Destroy => {}
            _ => {}
        }
    }

    fn destroyed(&self, state: &mut D, _client: ClientId, resource: &ZxdgImportedV2) {
        if let Some((_, exported_state)) = state
            .xdg_foreign_state()
            .exported
            .iter_mut()
            .find(|(key, _)| key.as_str() == self.handle.as_str())
        {
            exported_state.imported_by.remove(resource);
        }

        invalidate_relationship_for(state, &self.handle, Some(resource));
    }
}
