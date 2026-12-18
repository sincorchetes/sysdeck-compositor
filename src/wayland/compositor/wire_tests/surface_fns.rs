// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo
//! The functions of the compositor module that walk a tree of surfaces and tell a client what is preferred

use super::*;
use crate::{
    utils::Transform,
    wayland::{
        compositor::{
            TraversalAction, send_surface_state, with_surface_tree_downward, with_surface_tree_upward,
        },
        wire::events_in,
    },
};
use wayland_server::protocol::wl_surface::WlSurface;

const PREFERRED_BUFFER_SCALE: u16 = 2;
const PREFERRED_BUFFER_TRANSFORM: u16 = 3;

/// The surfaces visited, in order, by a walk of the tree of `root`
fn visited(root: &WlSurface, downward: bool) -> Vec<WlSurface> {
    let mut order = Vec::new();
    let (filter, processor, post) = (
        |_: &WlSurface, _: &_, _: &()| TraversalAction::DoChildren(()),
        |surface: &WlSurface, _: &_, _: &()| order.push(surface.clone()),
        |_: &WlSurface, _: &_, _: &()| true,
    );
    if downward {
        with_surface_tree_downward(root, (), filter, processor, post);
    } else {
        with_surface_tree_upward(root, (), filter, processor, post);
    }
    order
}

/// A parent with two children, the second above the first, as server surfaces
fn tree(wire: &mut Wire) -> (WlSurface, WlSurface, WlSurface) {
    let parent = wire.surface();
    let (first, second) = (wire.surface(), wire.surface());
    wire.subsurface(first, parent);
    wire.subsurface(second, parent);
    (
        wire.server_surface(parent),
        wire.server_surface(first),
        wire.server_surface(second),
    )
}

#[test]
fn walking_a_tree_upward_goes_from_the_bottom_to_the_top() {
    let mut wire = Wire::new();
    let (parent, first, second) = tree(&mut wire);

    assert_eq!(visited(&parent, false), vec![parent, first, second]);
}

#[test]
fn walking_a_tree_downward_goes_from_the_top_to_the_bottom() {
    let mut wire = Wire::new();
    let (parent, first, second) = tree(&mut wire);

    assert_eq!(visited(&parent, true), vec![second, first, parent]);
}

#[test]
fn a_surface_without_children_is_a_tree_of_one() {
    let mut wire = Wire::new();
    let id = wire.surface();
    let surface = wire.server_surface(id);

    assert_eq!(visited(&surface, false), vec![surface.clone()]);
    assert_eq!(visited(&surface, true), vec![surface]);
}

#[test]
fn a_filter_can_skip_the_children() {
    let mut wire = Wire::new();
    let (parent, _, _) = tree(&mut wire);
    let mut count = 0;

    with_surface_tree_upward(
        &parent,
        (),
        |_, _, _| TraversalAction::SkipChildren,
        |_, _, _| count += 1,
        |_, _, _| true,
    );

    assert_eq!(count, 1);
}

/// The events of `surface` that say what the compositor prefers, after `send`
fn preferences(wire: &mut Wire, id: u32, send: impl FnOnce(&WlSurface)) -> Vec<(u16, Vec<u32>)> {
    let surface = wire.server_surface(id);
    send(&surface);
    events_in(&wire.client.messages(), id)
}

fn prefer(surface: &WlSurface, scale: i32, transform: Transform) {
    with_states(surface, |data| {
        send_surface_state(surface, data, scale, transform)
    });
}

#[test]
fn a_surface_is_told_a_scale_and_a_transform_that_differ_from_what_it_has() {
    let mut wire = Wire::new();
    let id = wire.surface();

    let sent = preferences(&mut wire, id, |surface| prefer(surface, 2, Transform::_90));

    assert_eq!(
        sent,
        vec![
            (PREFERRED_BUFFER_SCALE, vec![2]),
            (PREFERRED_BUFFER_TRANSFORM, vec![1])
        ]
    );
}

#[test]
fn what_the_surface_already_knows_is_not_sent_again() {
    let mut wire = Wire::new();
    let id = wire.surface();
    preferences(&mut wire, id, |surface| prefer(surface, 2, Transform::_90));

    let again = preferences(&mut wire, id, |surface| prefer(surface, 2, Transform::_90));
    let scale_only = preferences(&mut wire, id, |surface| prefer(surface, 3, Transform::_90));
    let transform_only = preferences(&mut wire, id, |surface| prefer(surface, 3, Transform::_180));

    assert_eq!(again, vec![]);
    assert_eq!(scale_only, vec![(PREFERRED_BUFFER_SCALE, vec![3])]);
    assert_eq!(transform_only, vec![(PREFERRED_BUFFER_TRANSFORM, vec![2])]);
}

#[test]
fn the_default_is_not_sent() {
    let mut wire = Wire::new();
    let id = wire.surface();

    let sent = preferences(&mut wire, id, |surface| prefer(surface, 1, Transform::Normal));

    assert_eq!(sent, vec![]);
}

#[test]
fn a_surface_of_version_five_is_told_nothing() {
    let mut wire = Wire::new();
    let compositor = wire.client.bind_global_at("wl_compositor", 5);
    let id = wire.client.make(compositor, CREATE_SURFACE, &[], &[]);

    let sent = preferences(&mut wire, id, |surface| prefer(surface, 2, Transform::_90));

    assert_eq!(sent, vec![]);
}
