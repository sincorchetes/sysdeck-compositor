// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the popup manager

use super::*;
use crate::wayland::test_support::{TestServer, within_a_few_seconds};

#[test]
fn a_root_that_is_not_the_one_of_the_popup_does_not_match() {
    let server = TestServer::new();
    let toplevel = server.toplevel();
    let other = server.toplevel();

    assert!(root_matches(Some(&toplevel), &toplevel));
    assert!(!root_matches(Some(&other), &toplevel));
    assert!(!root_matches(None, &toplevel));
}

#[test]
fn a_chain_of_popups_ends_at_its_toplevel() {
    let server = TestServer::new();
    let toplevel = server.toplevel();
    let menu = server.popup(Some(&toplevel));
    let submenu = server.popup(Some(&menu));

    assert_eq!(root_surface_of(submenu).ok(), Some(toplevel));
}

#[test]
fn a_popup_without_a_parent_has_no_root() {
    let server = TestServer::new();
    let popup = server.popup(None);

    assert!(root_surface_of(popup).is_err());
}

#[test]
fn a_popup_that_is_its_own_parent_does_not_make_the_walk_endless() {
    let server = TestServer::new();
    let popup = server.popup(None);
    server.set_popup_parent(&popup, Some(&popup));

    let outcome = within_a_few_seconds({
        let popup = popup.clone();
        move || root_surface_of(popup).is_err()
    });

    assert_eq!(outcome, Some(true), "the walk never ends");
}

#[test]
fn two_popups_that_are_each_others_parent_do_not_make_the_walk_endless() {
    let server = TestServer::new();
    let (first, second) = (server.popup(None), server.popup(None));
    server.set_popup_parent(&first, Some(&second));
    server.set_popup_parent(&second, Some(&first));

    let outcome = within_a_few_seconds({
        let first = first.clone();
        move || root_surface_of(first).is_err()
    });

    assert_eq!(outcome, Some(true), "the walk never ends");
}
