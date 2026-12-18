// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The hooks a protocol puts on a surface, and the roles a surface can take

use std::sync::atomic::Ordering;

use super::*;
use crate::wayland::compositor::{get_role, give_role};

#[test]
fn the_hooks_of_a_surface_run_on_commit_and_on_destruction() {
    let mut wire = Wire::new();
    let id = wire.surface();
    let surface = wire.server_surface(id);
    let hooks = wire.client.add_counting_hooks(&surface);

    wire.send(id, COMMIT, &[]);
    assert_eq!(hooks.pre_commit.load(Ordering::Relaxed), 1);
    assert_eq!(hooks.post_commit.load(Ordering::Relaxed), 1);
    assert_eq!(hooks.destruction.load(Ordering::Relaxed), 0);

    wire.send(id, 0, &[]);
    wire.client.messages();
    assert_eq!(hooks.destruction.load(Ordering::Relaxed), 1);
}

#[test]
fn a_hook_that_was_removed_does_not_run_any_more() {
    let mut wire = Wire::new();
    let id = wire.surface();
    let surface = wire.server_surface(id);
    let hooks = wire.client.add_counting_hooks(&surface);
    wire.client.remove_counting_hooks(&surface, &hooks);

    wire.send(id, COMMIT, &[]);
    wire.send(id, 0, &[]);
    wire.client.messages();

    assert_eq!(hooks.pre_commit.load(Ordering::Relaxed), 0);
    assert_eq!(hooks.post_commit.load(Ordering::Relaxed), 0);
    assert_eq!(hooks.destruction.load(Ordering::Relaxed), 0);
}

#[test]
fn removing_one_hook_leaves_the_others() {
    let mut wire = Wire::new();
    let id = wire.surface();
    let surface = wire.server_surface(id);
    let first = wire.client.add_counting_hooks(&surface);
    let second = wire.client.add_counting_hooks(&surface);
    wire.client.remove_counting_hooks(&surface, &first);

    wire.send(id, COMMIT, &[]);

    assert_eq!(first.pre_commit.load(Ordering::Relaxed), 0);
    assert_eq!(second.pre_commit.load(Ordering::Relaxed), 1);
}

#[test]
fn a_surface_takes_a_role_once() {
    let mut wire = Wire::new();
    let id = wire.surface();
    let surface = wire.server_surface(id);
    assert_eq!(get_role(&surface), None);

    assert!(give_role(&surface, "first").is_ok());
    assert!(
        give_role(&surface, "first").is_ok(),
        "the same role again is fine"
    );
    assert!(give_role(&surface, "second").is_err());

    assert_eq!(get_role(&surface), Some("first"));
}

#[test]
fn a_surface_with_a_role_cannot_become_a_subsurface_of_something_else() {
    let mut wire = Wire::new();
    let (parent, child) = (wire.surface(), wire.surface());
    let surface = wire.server_surface(child);
    give_role(&surface, "xdg_toplevel").unwrap();
    let subcompositor = wire.client.objects_of("wl_subcompositor")[0];

    wire.subsurface(child, parent);

    assert_eq!(wire.client.protocol_error(), Some((subcompositor, 0)));
}

#[test]
fn before_version_five_the_offset_of_attach_is_applied() {
    for version in [1, 4] {
        let mut wire = Wire::new();
        let compositor = wire.client.bind_global_at("wl_compositor", version);
        let surface = wire.client.make(compositor, CREATE_SURFACE, &[], &[]);

        wire.send(surface, ATTACH, &[0, 3, 4]);

        assert_eq!(wire.client.protocol_error(), None, "version {version}");
        assert_eq!(wire.attributes(surface, |a| a.buffer_delta), Some((3, 4).into()));
    }
}
