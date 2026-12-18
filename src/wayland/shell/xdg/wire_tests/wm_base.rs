// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `xdg_wm_base`: positioners, surfaces, and the ping that tells if a client is alive

use super::*;
use crate::{
    utils::Serial,
    wayland::{fuzz::XdgCall, shell::xdg::PingError},
};

const PING: u16 = 0;
const DEFUNCT_SURFACES: u32 = 1;
const UNRESPONSIVE: u32 = 6;

#[test]
fn binding_the_shell_tells_the_compositor_of_a_new_client() {
    let shell = Shell::new();

    assert_eq!(shell.client.xdg_calls(), vec![XdgCall::NewClient]);
}

#[test]
fn a_client_can_make_a_positioner() {
    let mut shell = Shell::new();
    let wm_base = shell.wm_base();

    let positioner = shell.client.make(wm_base, CREATE_POSITIONER, &[], &[]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    assert!(
        shell
            .client
            .has_object::<wayland_protocols::xdg::shell::server::xdg_positioner::XdgPositioner>(positioner)
    );
}

#[test]
fn a_shell_destroyed_with_no_surfaces_is_fine_and_the_compositor_is_told() {
    let mut shell = Shell::new();
    let wm_base = shell.wm_base();

    shell.client.send(wm_base, WM_BASE_DESTROY, &[]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    assert!(shell.client.xdg_calls().contains(&XdgCall::ClientDestroyed));
}

#[test]
fn a_shell_destroyed_before_its_surfaces_is_a_protocol_error() {
    let mut shell = Shell::new();
    let surface = shell.surface();
    shell.xdg_surface(surface);
    let wm_base = shell.wm_base();

    shell.client.send(wm_base, WM_BASE_DESTROY, &[]);

    assert_eq!(shell.client.protocol_error(), Some((wm_base, DEFUNCT_SURFACES)));
}

#[test]
fn a_shell_destroyed_after_its_surfaces_were_is_fine() {
    let mut shell = Shell::new();
    let surface = shell.surface();
    let xdg_surface = shell.xdg_surface(surface);
    let wm_base = shell.wm_base();
    shell.client.send(xdg_surface, XDG_SURFACE_DESTROY, &[]);

    shell.client.send(wm_base, WM_BASE_DESTROY, &[]);

    assert_eq!(shell.client.protocol_error(), None);
}

#[test]
fn a_ping_is_told_to_the_client_and_its_pong_to_the_compositor() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();
    let client = shell.client.toplevels()[0].client();
    let wm_base = shell.wm_base();
    let _ = window;

    assert!(client.send_ping(Serial::from(77)).is_ok());
    assert_eq!(shell.events(wm_base), vec![(PING, vec![77])]);

    shell.client.send(wm_base, PONG, &[77]);
    shell.client.messages();
    assert!(shell.client.xdg_calls().contains(&XdgCall::ClientPong));
}

#[test]
fn a_second_ping_waits_for_the_first_pong() {
    let mut shell = Shell::new();
    shell.toplevel();
    let client = shell.client.toplevels()[0].client();
    let wm_base = shell.wm_base();
    client.send_ping(Serial::from(5)).unwrap();

    let again = client.send_ping(Serial::from(6));

    assert!(matches!(again, Err(PingError::PingAlreadyPending(pending)) if pending == Serial::from(5)));

    shell.client.send(wm_base, PONG, &[5]);
    shell.client.messages();
    assert!(client.send_ping(Serial::from(6)).is_ok());
}

#[test]
fn a_pong_with_another_serial_is_ignored() {
    let mut shell = Shell::new();
    shell.toplevel();
    let client = shell.client.toplevels()[0].client();
    let wm_base = shell.wm_base();
    client.send_ping(Serial::from(5)).unwrap();

    shell.client.send(wm_base, PONG, &[6]);
    shell.client.messages();

    assert!(!shell.client.xdg_calls().contains(&XdgCall::ClientPong));
    assert!(client.send_ping(Serial::from(7)).is_err());
}

#[test]
fn a_client_that_does_not_answer_can_be_killed() {
    let mut shell = Shell::new();
    shell.toplevel();
    let client = shell.client.toplevels()[0].client();
    let wm_base = shell.wm_base();

    assert!(client.unresponsive().is_ok());

    assert_eq!(shell.client.protocol_error(), Some((wm_base, UNRESPONSIVE)));
}

#[test]
fn a_client_that_is_gone_cannot_be_pinged_or_killed() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let client = shell.client.toplevels()[0].client();
    let wm_base = shell.wm_base();
    assert!(client.alive());
    shell.client.send(window.toplevel, 0, &[]);
    shell.client.send(window.xdg_surface, XDG_SURFACE_DESTROY, &[]);
    shell.client.send(wm_base, WM_BASE_DESTROY, &[]);
    shell.client.messages();

    assert!(!client.alive());
    assert!(matches!(
        client.send_ping(Serial::from(1)),
        Err(PingError::DeadSurface)
    ));
    assert!(client.unresponsive().is_err());
    assert!(client.with_data(|_| ()).is_err());
}

#[test]
fn the_compositor_keeps_data_for_a_shell_client() {
    let mut shell = Shell::new();
    shell.toplevel();
    let client = shell.client.toplevels()[0].client();

    client.with_data(|data| data.insert_if_missing(|| 7u32)).unwrap();

    assert_eq!(
        client.with_data(|data| data.get::<u32>().copied()).unwrap(),
        Some(7)
    );
}
