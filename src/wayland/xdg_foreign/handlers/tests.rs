// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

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
