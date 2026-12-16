// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::collections::HashSet;

use wayland_protocols::xdg::foreign::zv2::server::{
    zxdg_exported_v2::{self, ZxdgExportedV2},
    zxdg_exporter_v2::{self, ZxdgExporterV2},
    zxdg_imported_v2::{self, ZxdgImportedV2},
    zxdg_importer_v2::{self, ZxdgImporterV2},
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, New, Resource, backend::ClientId};

use crate::wayland::{
    Dispatch2, GlobalData, GlobalDispatch2, compositor,
    shell::{
        is_valid_parent,
        xdg::{XDG_TOPLEVEL_ROLE, XdgShellHandler, XdgToplevelSurfaceData},
    },
};

use super::{ExportedState, XdgExportedUserData, XdgForeignHandle, XdgForeignHandler, XdgImportedUserData};

//
// Export
//

impl<D> GlobalDispatch2<ZxdgExporterV2, D> for GlobalData
where
    D: Dispatch<ZxdgExporterV2, GlobalData>,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZxdgExporterV2>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}

impl<D> Dispatch2<ZxdgExporterV2, D> for GlobalData
where
    D: Dispatch<ZxdgExportedV2, XdgExportedUserData>,
    D: XdgForeignHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        resource: &ZxdgExporterV2,
        request: zxdg_exporter_v2::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zxdg_exporter_v2::Request::ExportToplevel { id, surface } => {
                if compositor::get_role(&surface) != Some(XDG_TOPLEVEL_ROLE) {
                    resource.post_error(
                        zxdg_exporter_v2::Error::InvalidSurface,
                        "exported surface had an invalid role",
                    );
                    return;
                }

                let handle = XdgForeignHandle::new();
                let exported = data_init.init(
                    id,
                    XdgExportedUserData {
                        handle: handle.clone(),
                    },
                );
                exported.handle(handle.as_str().to_owned());

                state.xdg_foreign_state().exported.insert(
                    handle,
                    ExportedState {
                        exported_surface: surface,
                        requested_children: Vec::new(),
                        imported_by: HashSet::new(),
                    },
                );
            }
            zxdg_exporter_v2::Request::Destroy => {}
            _ => {}
        }
    }
}

impl<D> Dispatch2<ZxdgExportedV2, D> for XdgExportedUserData
where
    D: XdgForeignHandler + XdgShellHandler,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        _resource: &ZxdgExportedV2,
        _request: zxdg_exported_v2::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
    }

    fn destroyed(&self, state: &mut D, _client: ClientId, _resource: &ZxdgExportedV2) {
        // Revoke the previously exported surface.
        // This invalidates any relationship the importer may have set up using the xdg_imported created given the handle sent via xdg_exported.handle.
        // The importers are told: their object is of no use now (`zxdg_imported_v2.destroyed`).
        if let Some(exported_state) = state.xdg_foreign_state().exported.get(&self.handle) {
            for imported in &exported_state.imported_by {
                imported.destroyed();
            }
        }
        invalidate_all_relationships(state, &self.handle);
        state.xdg_foreign_state().exported.remove(&self.handle);
    }
}

//
// Import
//

impl<D> GlobalDispatch2<ZxdgImporterV2, D> for GlobalData
where
    D: Dispatch<ZxdgImporterV2, GlobalData>,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZxdgImporterV2>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}

impl<D: XdgForeignHandler> Dispatch2<ZxdgImporterV2, D> for GlobalData
where
    D: Dispatch<ZxdgImportedV2, XdgImportedUserData>,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        _resource: &ZxdgImporterV2,
        request: zxdg_importer_v2::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zxdg_importer_v2::Request::ImportToplevel { id, handle } => {
                let exported = state
                    .xdg_foreign_state()
                    .exported
                    .iter_mut()
                    .find(|(key, _)| key.as_str() == handle.as_str());

                let imported = data_init.init(
                    id,
                    XdgImportedUserData {
                        handle: XdgForeignHandle(handle),
                    },
                );

                match exported {
                    Some((_, state)) => {
                        state.imported_by.insert(imported);
                    }
                    None => {
                        imported.destroyed();
                    }
                }
            }
            zxdg_importer_v2::Request::Destroy => {}
            _ => {}
        }
    }
}

/// What `zxdg_imported_v2.set_parent_of` did to the surface it was asked about
#[derive(Debug, PartialEq, Eq)]
enum ParentAssignment {
    /// The surface is not an xdg_toplevel; nothing was done
    NotAToplevel,
    /// The parent would be the surface itself or one of its descendants
    Invalid,
    /// The parent was set; `changed` says if it was a different one than before
    Set { changed: bool },
}

/// Makes `parent` the parent of the toplevel `child`
fn assign_parent(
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

fn invalidate_all_relationships<D>(state: &mut D, handle: &XdgForeignHandle)
where
    D: XdgForeignHandler + XdgShellHandler,
{
    invalidate_relationship_for(state, handle, None);
}

pub(super) fn invalidate_relationship_for<D>(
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
fn clear_parent_of(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::test_support::{TestServer, within_a_few_seconds};

    #[test]
    fn a_toplevel_cannot_be_made_its_own_parent() {
        let server = TestServer::new();
        let window = server.toplevel();

        let outcome = within_a_few_seconds({
            let window = window.clone();
            move || assign_parent(&window, &window)
        });

        assert_eq!(
            outcome,
            Some(ParentAssignment::Invalid),
            "it hangs or is accepted"
        );
    }

    #[test]
    fn a_child_cannot_become_the_parent_of_its_own_parent() {
        let server = TestServer::new();
        let (parent, child) = (server.toplevel(), server.toplevel());
        assert_eq!(
            assign_parent(&child, &parent),
            ParentAssignment::Set { changed: true }
        );

        assert_eq!(assign_parent(&parent, &child), ParentAssignment::Invalid);
    }

    #[test]
    fn setting_the_same_parent_again_changes_nothing() {
        let server = TestServer::new();
        let (parent, child) = (server.toplevel(), server.toplevel());
        assert_eq!(
            assign_parent(&child, &parent),
            ParentAssignment::Set { changed: true }
        );

        assert_eq!(
            assign_parent(&child, &parent),
            ParentAssignment::Set { changed: false }
        );
    }

    #[test]
    fn a_surface_that_is_not_a_toplevel_is_left_alone() {
        let server = TestServer::new();
        let (parent, plain) = (server.toplevel(), server.surface());

        assert_eq!(assign_parent(&plain, &parent), ParentAssignment::NotAToplevel);
    }
}

#[cfg(test)]
mod revocation_tests {
    use super::*;
    use crate::wayland::test_support::TestServer;
    use wayland_server::protocol::wl_surface::WlSurface;

    fn set_parent(child: &WlSurface, parent: &WlSurface) {
        assert_eq!(
            assign_parent(child, parent),
            ParentAssignment::Set { changed: true }
        );
    }

    fn parent_of(surface: &WlSurface) -> Option<WlSurface> {
        compositor::with_states(surface, |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .unwrap()
                .lock()
                .unwrap()
                .parent
                .clone()
        })
    }

    #[test]
    fn every_child_of_a_revoked_export_loses_its_parent_not_only_the_last() {
        let server = TestServer::new();
        let (exported, first, second) = (server.toplevel(), server.toplevel(), server.toplevel());
        set_parent(&first, &exported);
        set_parent(&second, &exported);

        let cleared = clear_parent_of(&[first.clone(), second.clone()], &exported);

        assert_eq!(cleared, vec![first.clone(), second.clone()]);
        assert_eq!(parent_of(&first), None);
        assert_eq!(parent_of(&second), None);
    }

    #[test]
    fn a_child_that_has_another_parent_by_now_keeps_it() {
        let server = TestServer::new();
        let (exported, other, child) = (server.toplevel(), server.toplevel(), server.toplevel());
        set_parent(&child, &exported);
        set_parent(&child, &other);

        assert!(clear_parent_of(&[child.clone()], &exported).is_empty());
        assert_eq!(parent_of(&child), Some(other));
    }
}
