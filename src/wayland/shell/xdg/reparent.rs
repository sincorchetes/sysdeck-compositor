// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What happens to the children of a toplevel that unmaps
//!
//! The protocol says that the children of an unmapped toplevel are managed as if the parent of
//! that toplevel were their parent. The role of the unmapped toplevel is reset, which drops its own
//! parent, so its children must not keep pointing at it: a client that then makes one of them the
//! parent of the unmapped one would be told `invalid_parent` for a loop that is not one.

use wayland_server::protocol::wl_surface::WlSurface;

use super::XdgToplevelSurfaceData;
use crate::wayland::compositor;

/// Gives `new_parent` as parent to every toplevel of `toplevels` whose parent is `unmapped`
///
/// Returns the surfaces whose parent changed. No state of `unmapped` is taken, so it may be
/// called once the commit that unmapped it has released its locks.
pub(super) fn reparent_children<'a>(
    toplevels: impl IntoIterator<Item = &'a WlSurface>,
    unmapped: &WlSurface,
    new_parent: Option<&WlSurface>,
) -> Vec<WlSurface> {
    let mut changed = Vec::new();
    for surface in toplevels.into_iter().filter(|surface| *surface != unmapped) {
        let reparented = compositor::with_states(surface, |states| {
            let Some(role) = states.data_map.get::<XdgToplevelSurfaceData>() else {
                return false;
            };
            let mut role = role.lock().unwrap();
            if role.parent.as_ref() != Some(unmapped) {
                return false;
            }
            role.parent = new_parent.cloned();
            true
        });
        if reparented {
            changed.push(surface.clone());
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::test_support::TestServer;

    fn set_parent(surface: &WlSurface, parent: Option<&WlSurface>) {
        compositor::with_states(surface, |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .unwrap()
                .lock()
                .unwrap()
                .parent = parent.cloned();
        });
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
    fn the_children_of_an_unmapped_toplevel_get_its_parent() {
        let server = TestServer::new();
        let (grandparent, unmapped, child, other) = (
            server.toplevel(),
            server.toplevel(),
            server.toplevel(),
            server.toplevel(),
        );
        set_parent(&unmapped, Some(&grandparent));
        set_parent(&child, Some(&unmapped));
        set_parent(&other, Some(&grandparent));
        let all = [
            grandparent.clone(),
            unmapped.clone(),
            child.clone(),
            other.clone(),
        ];

        let changed = reparent_children(&all, &unmapped, Some(&grandparent));

        assert_eq!(changed, vec![child.clone()]);
        assert_eq!(parent_of(&child), Some(grandparent.clone()));
        assert_eq!(parent_of(&other), Some(grandparent));
    }

    #[test]
    fn the_children_of_an_unmapped_toplevel_with_no_parent_get_none() {
        let server = TestServer::new();
        let (unmapped, child) = (server.toplevel(), server.toplevel());
        set_parent(&child, Some(&unmapped));

        let changed = reparent_children([&unmapped, &child], &unmapped, None);

        assert_eq!(changed, vec![child.clone()]);
        assert_eq!(parent_of(&child), None);
    }

    #[test]
    fn once_reparented_the_unmapped_toplevel_may_take_its_old_child_as_parent() {
        let server = TestServer::new();
        let (unmapped, child) = (server.toplevel(), server.toplevel());
        set_parent(&child, Some(&unmapped));
        assert!(!crate::wayland::shell::is_valid_parent(&unmapped, &child));

        reparent_children([&unmapped, &child], &unmapped, None);

        assert!(crate::wayland::shell::is_valid_parent(&unmapped, &child));
    }

    #[test]
    fn a_surface_that_is_not_a_toplevel_is_left_alone() {
        let server = TestServer::new();
        let (unmapped, plain) = (server.toplevel(), server.surface());

        assert!(reparent_children([&plain], &unmapped, None).is_empty());
    }
}
