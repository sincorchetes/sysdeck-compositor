// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `xdg_surface`: giving it a role, its window geometry, the configures it acknowledges and its commit

use super::*;
use crate::{
    utils::Rectangle,
    wayland::{compositor::with_states, fuzz::XdgCall, shell::xdg::SurfaceCachedState},
};

const GET_TOPLEVEL_OPCODE: u16 = GET_TOPLEVEL;
const ROLE: u32 = 0;
const NOT_CONSTRUCTED: u32 = 1;
const ALREADY_CONSTRUCTED: u32 = 2;
const UNCONFIGURED_BUFFER: u32 = 3;
const INVALID_SERIAL: u32 = 4;
const INVALID_SIZE: u32 = 5;
const INVALID_SURFACE_STATE: u32 = 4;

/// The serial of the configure the compositor sent for the toplevel
fn first_serial(shell: &mut Shell, window: Window) -> u32 {
    shell
        .events(window.xdg_surface)
        .iter()
        .find(|(opcode, _)| *opcode == 0)
        .map(|(_, words)| words[0])
        .expect("a configure")
}

#[test]
fn a_toplevel_is_known_to_the_compositor_and_to_the_shell() {
    let mut shell = Shell::new();

    let window = shell.toplevel();
    shell.client.messages();

    assert!(shell.client.xdg_calls().contains(&XdgCall::NewToplevel));
    assert_eq!(shell.client.toplevels().len(), 1);
    assert!(shell.client.shell_finds_toplevel(window.toplevel));
}

#[test]
fn an_xdg_surface_without_a_role_cannot_have_a_geometry_or_ack() {
    for (opcode, words) in [
        (SET_WINDOW_GEOMETRY, vec![0, 0, 10, 10]),
        (ACK_CONFIGURE, vec![1]),
    ] {
        let mut shell = Shell::new();
        let surface = shell.surface();
        let xdg_surface = shell.xdg_surface(surface);

        shell.client.send(xdg_surface, opcode, &words);

        assert_eq!(
            shell.client.protocol_error(),
            Some((xdg_surface, NOT_CONSTRUCTED)),
            "{opcode}"
        );
    }
}

#[test]
fn an_xdg_surface_without_a_role_can_be_destroyed() {
    let mut shell = Shell::new();
    let surface = shell.surface();
    let xdg_surface = shell.xdg_surface(surface);

    shell.client.send(xdg_surface, XDG_SURFACE_DESTROY, &[]);

    assert_eq!(shell.client.protocol_error(), None);
}

#[test]
fn an_xdg_surface_destroyed_before_its_toplevel_is_a_protocol_error() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let wm_base = shell.wm_base();

    shell.client.send(window.xdg_surface, XDG_SURFACE_DESTROY, &[]);

    assert_eq!(shell.client.protocol_error(), Some((wm_base, ROLE)));
}

#[test]
fn an_xdg_surface_destroyed_after_its_toplevel_is_fine() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.send(window.toplevel, 0, &[]);

    shell.client.send(window.xdg_surface, XDG_SURFACE_DESTROY, &[]);

    assert_eq!(shell.client.protocol_error(), None);
}

#[test]
fn an_xdg_surface_cannot_have_two_toplevels() {
    let mut shell = Shell::new();
    let window = shell.toplevel();

    shell
        .client
        .make(window.xdg_surface, GET_TOPLEVEL_OPCODE, &[], &[]);

    assert_eq!(
        shell.client.protocol_error(),
        Some((window.xdg_surface, ALREADY_CONSTRUCTED))
    );
}

#[test]
fn a_surface_with_a_role_cannot_become_a_toplevel() {
    let mut shell = Shell::new();
    let wm_base = shell.wm_base();
    let surface = shell.surface();
    let server = shell
        .client
        .resource::<wayland_server::protocol::wl_surface::WlSurface>(surface);
    crate::wayland::compositor::give_role(&server, "another").unwrap();
    let xdg_surface = shell.xdg_surface(surface);

    shell.client.make(xdg_surface, GET_TOPLEVEL_OPCODE, &[], &[]);

    assert_eq!(shell.client.protocol_error(), Some((wm_base, ROLE)));
}

#[test]
fn the_window_geometry_is_kept_as_it_was_given() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();

    shell
        .client
        .send(window.xdg_surface, SET_WINDOW_GEOMETRY, &[1, 2, 30, 40]);
    shell.client.messages();

    let surface = shell
        .client
        .resource::<wayland_server::protocol::wl_surface::WlSurface>(window.surface);
    let geometry = with_states(&surface, |states| {
        states.cached_state.get::<SurfaceCachedState>().pending().geometry
    });
    assert_eq!(geometry, Some(Rectangle::new((1, 2).into(), (30, 40).into())));
}

#[test]
fn a_window_geometry_without_area_is_a_protocol_error() {
    for (width, height) in [(0, 10), (10, 0), (-1, 10), (10, -1)] {
        let mut shell = Shell::new();
        let window = shell.toplevel();
        shell.client.messages();

        shell.client.send(
            window.xdg_surface,
            SET_WINDOW_GEOMETRY,
            &[0, 0, width as u32, height as u32],
        );

        assert_eq!(
            shell.client.protocol_error(),
            Some((window.xdg_surface, INVALID_SIZE)),
            "{width}x{height}"
        );
    }
}

#[test]
fn a_window_geometry_of_one_pixel_is_fine() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();

    shell
        .client
        .send(window.xdg_surface, SET_WINDOW_GEOMETRY, &[0, 0, 1, 1]);

    assert_eq!(shell.client.protocol_error(), None);
}

#[test]
fn acknowledging_a_configure_tells_the_compositor() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let serial = first_serial(&mut shell, window);

    shell.client.send(window.xdg_surface, ACK_CONFIGURE, &[serial]);
    shell.client.messages();

    assert!(
        shell
            .client
            .xdg_calls()
            .contains(&XdgCall::AckConfigure { serial })
    );
    assert_eq!(shell.client.protocol_error(), None);
}

#[test]
fn acknowledging_a_serial_that_was_never_sent_is_a_protocol_error() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let wm_base = shell.wm_base();
    let serial = first_serial(&mut shell, window);

    shell
        .client
        .send(window.xdg_surface, ACK_CONFIGURE, &[serial + 1000]);

    assert_eq!(
        shell.client.protocol_error(),
        Some((wm_base, INVALID_SURFACE_STATE))
    );
    let _ = INVALID_SERIAL;
}

#[test]
fn a_buffer_before_the_first_ack_is_a_protocol_error() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let buffer = shell.client.shm_buffer(4, 4);
    shell.client.send(window.surface, 1, &[buffer, 0, 0]);

    shell.client.send(window.surface, 6, &[]);

    assert_eq!(
        shell.client.protocol_error(),
        Some((window.xdg_surface, UNCONFIGURED_BUFFER))
    );
}

#[test]
fn a_buffer_after_the_ack_maps_the_toplevel() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let serial = first_serial(&mut shell, window);
    shell.client.send(window.xdg_surface, ACK_CONFIGURE, &[serial]);
    let buffer = shell.client.shm_buffer(4, 4);
    shell.client.send(window.surface, 1, &[buffer, 0, 0]);

    shell.client.send(window.surface, 6, &[]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    let toplevel = shell.client.toplevels().remove(0);
    assert!(toplevel.with_committed_state(|state| state.is_some()));
}

#[test]
fn a_toplevel_that_unmaps_starts_over() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let serial = first_serial(&mut shell, window);
    shell.client.send(window.xdg_surface, ACK_CONFIGURE, &[serial]);
    let buffer = shell.client.shm_buffer(4, 4);
    shell.client.send(window.surface, 1, &[buffer, 0, 0]);
    shell.client.send(window.surface, 6, &[]);
    shell.client.messages();
    let toplevel = shell.client.toplevels().remove(0);
    assert!(toplevel.with_committed_state(|state| state.is_some()));

    shell.client.send(window.surface, 1, &[0, 0, 0]);
    shell.client.send(window.surface, 6, &[]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    assert!(toplevel.with_committed_state(|state| state.is_none()));
}
