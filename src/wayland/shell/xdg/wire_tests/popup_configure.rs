// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the compositor tells a popup: its geometry, a new one after a reposition, and when it may

use super::{popups::*, *};
use crate::wayland::{fuzz::XdgCall, shell::xdg::PopupConfigureError};

const REPOSITIONED: u16 = 2;
const REPOSITION: u16 = 2;

#[test]
fn the_compositor_configures_a_popup_with_the_geometry_of_its_positioner() {
    let (mut shell, _, popup) = with_popup();
    let handle = shell.client.popups().remove(0);
    assert!(!handle.is_initial_configure_sent());
    assert!(handle.has_pending_changes());

    let serial = handle.send_configure().expect("the first configure");

    assert!(handle.is_initial_configure_sent());
    assert!(!handle.has_pending_changes());
    let events = shell.events(popup.popup);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, CONFIGURE);
    assert_eq!(events[0].1[2..], [30, 20]);
    let _ = serial;
}

#[test]
fn a_popup_that_is_not_reactive_is_configured_only_once() {
    let (mut shell, _, popup) = with_popup();
    let handle = shell.client.popups().remove(0);
    handle.send_configure().unwrap();
    let serial = configure_serial(&mut shell, popup);
    shell.client.send(popup.xdg_surface, ACK_CONFIGURE, &[serial]);
    shell.client.messages();

    assert!(matches!(
        handle.send_configure(),
        Err(PopupConfigureError::NotReactive)
    ));
}

#[test]
fn a_reactive_popup_can_be_configured_again_once_it_is_mapped() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let positioner = shell.positioner(true);
    let popup = shell.popup_of(window.xdg_surface, positioner);
    let handle = shell.client.popups().remove(0);
    handle.send_configure().unwrap();
    let serial = configure_serial(&mut shell, popup);
    shell.client.send(popup.xdg_surface, ACK_CONFIGURE, &[serial]);
    let buffer = shell.client.shm_buffer(4, 4);
    shell.client.send(popup.surface, 1, &[buffer, 0, 0]);
    shell.client.send(popup.surface, 6, &[]);
    shell.client.messages();

    assert!(handle.send_configure().is_ok());
    assert!(handle.with_committed_state(|state| state.is_some()));
}

#[test]
fn a_popup_of_an_old_version_cannot_be_configured_twice() {
    let mut shell = Shell::new();
    let wm_base = shell.client.bind_global_at("xdg_wm_base", 2);
    let window_surface = shell.surface();
    let window_xdg = shell
        .client
        .make(wm_base, GET_XDG_SURFACE, &[], &[window_surface]);
    shell.client.make(window_xdg, GET_TOPLEVEL, &[], &[]);
    let positioner = shell.client.make(wm_base, CREATE_POSITIONER, &[], &[]);
    shell.client.send(positioner, 1, &[30, 20]);
    shell.client.send(positioner, 2, &[5, 5, 10, 10]);
    let surface = shell.surface();
    let xdg_surface = shell.client.make(wm_base, GET_XDG_SURFACE, &[], &[surface]);
    shell
        .client
        .make(xdg_surface, GET_POPUP, &[], &[window_xdg, positioner]);
    shell.client.messages();
    let handle = shell.client.popups().remove(0);
    handle.send_configure().unwrap();

    assert!(matches!(
        handle.send_configure(),
        Err(PopupConfigureError::AlreadyConfigured)
    ));
}

#[test]
fn pending_changes_are_configured_and_nothing_pending_is_not() {
    let (mut shell, _, popup) = with_popup();
    let handle = shell.client.popups().remove(0);
    assert!(matches!(handle.send_pending_configure(), Ok(Some(_))));
    assert!(matches!(handle.send_pending_configure(), Ok(None)));
    shell.events(popup.popup);

    handle.with_pending_state(|state| state.geometry.loc = (7, 8).into());
    assert!(handle.has_pending_changes());
}

#[test]
fn a_repositioned_popup_tells_the_token_and_the_new_geometry() {
    let (mut shell, _, popup) = with_popup();
    let handle = shell.client.popups().remove(0);

    handle.send_repositioned(42);

    let events = shell.events(popup.popup);
    assert_eq!(events[0], (REPOSITIONED, vec![42]));
    assert_eq!(events[1].0, CONFIGURE);
}

#[test]
fn the_compositor_is_told_of_a_reposition_with_its_token() {
    let (mut shell, _, popup) = with_popup();
    let positioner = shell.positioner(true);

    shell.client.send(popup.popup, REPOSITION, &[positioner, 9]);
    shell.client.messages();

    assert!(
        shell
            .client
            .xdg_calls()
            .contains(&XdgCall::Reposition { token: 9 })
    );
}
