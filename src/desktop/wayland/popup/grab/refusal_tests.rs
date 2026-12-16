// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the refusal of a grab

use super::*;
use crate::wayland::test_support::TestServer;

#[test]
fn the_first_grab_of_a_popup_of_a_toplevel_is_fine() {
    let server = TestServer::new();
    let toplevel = server.toplevel();
    assert!(grab_refusal(None, &toplevel, false, false).is_none());
}

#[test]
fn the_first_grab_of_a_popup_of_a_popup_that_did_not_grab_is_refused() {
    let server = TestServer::new();
    let menu = server.popup(None);
    assert!(matches!(
        grab_refusal(None, &menu, true, false),
        Some(PopupGrabError::NotTheTopmostPopup)
    ));
}

#[test]
fn a_dismissed_parent_dismisses_the_popup() {
    let server = TestServer::new();
    let menu = server.popup(None);
    assert!(matches!(
        grab_refusal(None, &menu, true, true),
        Some(PopupGrabError::ParentDismissed)
    ));
}

#[test]
fn the_parent_has_to_be_the_topmost_grab() {
    let server = TestServer::new();
    let (top, other) = (server.popup(None), server.popup(None));
    assert!(grab_refusal(Some(&top), &top, true, false).is_none());
    assert!(matches!(
        grab_refusal(Some(&top), &other, true, false),
        Some(PopupGrabError::NotTheTopmostPopup)
    ));
}
