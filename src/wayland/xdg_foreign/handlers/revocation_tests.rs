// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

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

    assert!(clear_parent_of(std::slice::from_ref(&child), &exported).is_empty());
    assert_eq!(parent_of(&child), Some(other));
}
