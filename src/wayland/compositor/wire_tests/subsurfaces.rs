// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_subcompositor` and `wl_subsurface`: the tree of surfaces, its order, sync and the position

use super::*;
use crate::wayland::compositor::{SubsurfaceCachedState, get_children, get_parent, is_sync_subsurface};

const SET_POSITION: u16 = 1;
const PLACE_ABOVE: u16 = 2;
const PLACE_BELOW: u16 = 3;
const SET_SYNC: u16 = 4;
const SET_DESYNC: u16 = 5;
const DESTROY: u16 = 0;
const SUBCOMPOSITOR_DESTROY: u16 = 0;
const BAD_SURFACE: u32 = 0;
const BAD_PARENT: u32 = 1;
const MAX_DEPTH: usize = 64;

/// A parent with this many children, as (parent, [(child surface, wl_subsurface)])
fn family(wire: &mut Wire, children: usize) -> (u32, Vec<(u32, u32)>) {
    let parent = wire.surface();
    let children = (0..children)
        .map(|_| {
            let child = wire.surface();
            (child, wire.subsurface(child, parent))
        })
        .collect();
    (parent, children)
}

#[test]
fn a_subsurface_has_its_parent_and_the_parent_has_it_as_a_child() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 1);
    let (child, _) = children[0];

    let (parent_surface, child_surface) = (wire.server_surface(parent), wire.server_surface(child));

    assert_eq!(get_parent(&child_surface), Some(parent_surface.clone()));
    assert_eq!(get_children(&parent_surface), vec![child_surface.clone()]);
    assert_eq!(get_parent(&parent_surface), None);
    assert_eq!(
        wire.client.subsurfaces_created(),
        vec![(child_surface, parent_surface)]
    );
}

#[test]
fn a_surface_cannot_be_a_subsurface_twice() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 1);
    let subcompositor = wire.client.objects_of("wl_subcompositor")[0];

    let _again = wire.subsurface(children[0].0, parent);

    assert_eq!(wire.client.protocol_error(), Some((subcompositor, BAD_SURFACE)));
}

#[test]
fn a_tree_cannot_be_deeper_than_the_cap() {
    let mut wire = Wire::new();
    let subcompositor = wire.client.objects_of("wl_subcompositor")[0];
    let mut parent = wire.surface();
    for _ in 0..MAX_DEPTH {
        let child = wire.surface();
        wire.subsurface(child, parent);
        parent = child;
    }
    wire.client.messages();
    assert_eq!(wire.client.protocol_error(), None);

    let one_more = wire.surface();
    wire.subsurface(one_more, parent);

    assert_eq!(wire.client.protocol_error(), Some((subcompositor, BAD_PARENT)));
}

#[test]
fn a_new_subsurface_is_synchronized() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 1);
    let child = wire.server_surface(children[0].0);

    assert!(is_sync_subsurface(&child));
    assert!(!is_sync_subsurface(&wire.server_surface(parent)));
}

#[test]
fn desync_and_sync_change_it() {
    let mut wire = Wire::new();
    let (_, children) = family(&mut wire, 1);
    let (child, subsurface) = children[0];

    wire.send(subsurface, SET_DESYNC, &[]);
    assert!(!is_sync_subsurface(&wire.server_surface(child)));

    wire.send(subsurface, SET_SYNC, &[]);
    assert!(is_sync_subsurface(&wire.server_surface(child)));
}

#[test]
fn a_child_of_a_synchronized_subsurface_is_synchronized_whatever_it_asks() {
    let mut wire = Wire::new();
    let root = wire.surface();
    let middle = wire.surface();
    let leaf = wire.surface();
    wire.subsurface(middle, root);
    let leaf_subsurface = wire.subsurface(leaf, middle);

    wire.send(leaf_subsurface, SET_DESYNC, &[]);

    assert!(is_sync_subsurface(&wire.server_surface(leaf)));
}

#[test]
fn a_child_of_a_desynchronized_subsurface_can_desynchronize() {
    let mut wire = Wire::new();
    let root = wire.surface();
    let middle = wire.surface();
    let leaf = wire.surface();
    let middle_subsurface = wire.subsurface(middle, root);
    let leaf_subsurface = wire.subsurface(leaf, middle);

    wire.send(middle_subsurface, SET_DESYNC, &[]);
    wire.send(leaf_subsurface, SET_DESYNC, &[]);

    assert!(!is_sync_subsurface(&wire.server_surface(leaf)));
}

#[test]
fn siblings_are_placed_above_and_below_each_other() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 2);
    let ((first, first_sub), (second, second_sub)) = (children[0], children[1]);
    let server: Vec<_> = [first, second]
        .iter()
        .map(|id| wire.server_surface(*id))
        .collect();
    let parent_surface = wire.server_surface(parent);
    assert_eq!(get_children(&parent_surface), server);

    wire.send(first_sub, PLACE_ABOVE, &[second as i32]);
    assert_eq!(
        get_children(&parent_surface),
        vec![server[1].clone(), server[0].clone()]
    );

    wire.send(first_sub, PLACE_BELOW, &[second as i32]);
    assert_eq!(get_children(&parent_surface), server);
    let _ = second_sub;
    assert_eq!(wire.client.protocol_error(), None);
}

#[test]
fn a_subsurface_can_be_placed_relative_to_its_parent() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 1);
    let (_, subsurface) = children[0];

    wire.send(subsurface, PLACE_BELOW, &[parent as i32]);
    wire.send(subsurface, PLACE_ABOVE, &[parent as i32]);

    assert_eq!(wire.client.protocol_error(), None);
}

#[test]
fn placing_relative_to_a_stranger_is_a_protocol_error() {
    for opcode in [PLACE_ABOVE, PLACE_BELOW] {
        let mut wire = Wire::new();
        let (_, children) = family(&mut wire, 1);
        let (_, subsurface) = children[0];
        let stranger = wire.surface();

        wire.send(subsurface, opcode, &[stranger as i32]);

        assert_eq!(
            wire.client.protocol_error(),
            Some((subsurface, BAD_SURFACE)),
            "{opcode}"
        );
    }
}

#[test]
fn a_subsurface_whose_parent_is_gone_is_inert_and_placing_it_is_no_error() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 1);
    let (_, subsurface) = children[0];
    let stranger = wire.surface();
    wire.send(parent, 0, &[]);
    wire.client.messages();

    wire.send(subsurface, PLACE_ABOVE, &[stranger as i32]);
    wire.send(subsurface, PLACE_BELOW, &[stranger as i32]);

    assert_eq!(wire.client.protocol_error(), None);
}

#[test]
fn the_position_is_applied_when_the_parent_commits() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 1);
    let (child, subsurface) = children[0];
    let child_surface = wire.server_surface(child);
    let location = |surface: &wayland_server::protocol::wl_surface::WlSurface, current: bool| {
        with_states(surface, |states| {
            let mut guard = states.cached_state.get::<SubsurfaceCachedState>();
            if current {
                guard.current().location
            } else {
                guard.pending().location
            }
        })
    };

    wire.send(subsurface, SET_POSITION, &[3, 4]);
    assert_eq!(location(&child_surface, false), (3, 4).into());
    assert_eq!(location(&child_surface, true), (0, 0).into());

    wire.send(child, COMMIT, &[]);
    assert_eq!(
        location(&child_surface, true),
        (0, 0).into(),
        "a synchronized child waits for its parent"
    );

    wire.send(parent, COMMIT, &[]);
    assert_eq!(location(&child_surface, true), (3, 4).into());
}

#[test]
fn the_position_of_a_client_with_a_scale_is_divided_by_it() {
    let mut wire = Wire::new();
    wire.client.compositor_client_state().set_client_scale(2.0);
    let (_, children) = family(&mut wire, 1);
    let (child, subsurface) = children[0];

    wire.send(subsurface, SET_POSITION, &[10, 20]);

    let surface = wire.server_surface(child);
    let pending = with_states(&surface, |states| {
        states
            .cached_state
            .get::<SubsurfaceCachedState>()
            .pending()
            .location
    });
    assert_eq!(pending, (5, 10).into());
}

#[test]
fn destroying_a_subsurface_detaches_the_surface_and_resets_it() {
    let mut wire = Wire::new();
    let (parent, children) = family(&mut wire, 1);
    let (child, subsurface) = children[0];
    wire.send(subsurface, SET_DESYNC, &[]);
    wire.send(subsurface, SET_POSITION, &[3, 4]);
    let child_surface = wire.server_surface(child);

    wire.send(subsurface, DESTROY, &[]);
    wire.client.messages();

    assert_eq!(get_parent(&child_surface), None);
    assert!(get_children(&wire.server_surface(parent)).is_empty());
    let pending = with_states(&child_surface, |states| {
        states
            .cached_state
            .get::<SubsurfaceCachedState>()
            .pending()
            .location
    });
    assert_eq!(pending, (0, 0).into());
    assert!(
        wire.client
            .has_object::<wayland_server::protocol::wl_surface::WlSurface>(child)
    );
}

#[test]
fn the_subcompositor_can_be_destroyed() {
    let mut wire = Wire::new();
    let subcompositor = wire.client.objects_of("wl_subcompositor")[0];

    wire.send(subcompositor, SUBCOMPOSITOR_DESTROY, &[]);
    wire.client.messages();

    assert_eq!(wire.client.protocol_error(), None);
    assert!(wire.client.objects_of("wl_subcompositor").is_empty());
}
