// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the surface tree

use super::*;
use crate::wayland::test_support::TestServer;

/// `n` surfaces each the subsurface of the one before, the first one being the root
fn chain(server: &TestServer, n: usize) -> Vec<WlSurface> {
    let mut surfaces = vec![server.surface()];
    for _ in 1..n {
        let child = server.surface();
        PrivateSurfaceData::set_parent(&child, surfaces.last().unwrap()).unwrap();
        surfaces.push(child);
    }
    surfaces
}

#[test]
fn a_tree_as_deep_as_the_limit_is_accepted() {
    let server = TestServer::new();
    // the root and `MAX_SUBSURFACE_DEPTH` levels under it
    let surfaces = chain(&server, MAX_SUBSURFACE_DEPTH + 1);
    assert_eq!(surfaces.len(), MAX_SUBSURFACE_DEPTH + 1);
}

#[test]
fn a_subsurface_below_the_limit_is_refused() {
    let server = TestServer::new();
    let surfaces = chain(&server, MAX_SUBSURFACE_DEPTH + 1);
    let one_too_many = server.surface();

    assert!(PrivateSurfaceData::set_parent(&one_too_many, surfaces.last().unwrap()).is_err());
    assert!(PrivateSurfaceData::get_parent(&one_too_many).is_none());
}

#[test]
fn two_chains_that_are_too_deep_together_cannot_be_joined() {
    let server = TestServer::new();
    // built bottom up: each surface is the parent of the one made before it
    let upper = chain(&server, MAX_SUBSURFACE_DEPTH / 2 + 1);
    let lower = chain(&server, MAX_SUBSURFACE_DEPTH / 2 + 1);

    // the bottom of `upper` takes the root of `lower` as a child: depth of both plus the new link
    assert!(PrivateSurfaceData::set_parent(&lower[0], upper.last().unwrap()).is_err());
}

#[test]
fn a_wide_tree_is_not_limited() {
    let server = TestServer::new();
    let root = server.surface();
    for _ in 0..500 {
        let child = server.surface();
        PrivateSurfaceData::set_parent(&child, &root).unwrap();
    }
    assert_eq!(PrivateSurfaceData::get_children(&root).len(), 500);
}

#[test]
fn a_long_chain_cannot_overflow_the_stack_through_a_commit() {
    let server = TestServer::new();
    let surfaces = chain(&server, MAX_SUBSURFACE_DEPTH + 1);
    // walks the whole tree with the recursive functions
    assert!(PrivateSurfaceData::is_ancestor(
        &surfaces[0],
        surfaces.last().unwrap()
    ));
}

#[test]
fn a_sibling_is_placed_above_another() {
    let server = TestServer::new();
    let (root, first, second) = (server.surface(), server.surface(), server.surface());
    PrivateSurfaceData::set_parent(&first, &root).unwrap();
    PrivateSurfaceData::set_parent(&second, &root).unwrap();

    assert!(PrivateSurfaceData::reorder(&first, Location::After, &second).is_ok());
    assert_eq!(PrivateSurfaceData::get_children(&root), vec![second, first]);
}

#[test]
fn a_surface_with_no_parent_is_not_placed_and_nothing_panics() {
    let server = TestServer::new();
    let (orphan, other) = (server.surface(), server.surface());
    assert!(PrivateSurfaceData::reorder(&orphan, Location::After, &other).is_err());
    assert!(PrivateSurfaceData::get_parent(&orphan).is_none());
}
