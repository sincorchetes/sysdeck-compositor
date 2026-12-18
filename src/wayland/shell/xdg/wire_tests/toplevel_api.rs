// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ToplevelSurface` and `XdgShellState`: what the compositor can do with a toplevel

use super::*;
use wayland_protocols::xdg::shell::server::xdg_toplevel::WmCapabilities;
use wayland_server::Resource;

const CLOSE: u16 = 1;
const CONFIGURE: u16 = 0;
const WM_CAPABILITIES: u16 = 3;

#[test]
fn closing_a_toplevel_tells_the_client() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();

    shell.client.toplevels()[0].send_close();

    assert_eq!(shell.events(window.toplevel), vec![(CLOSE, vec![])]);
}

#[test]
fn a_toplevel_that_was_configured_has_nothing_pending_until_the_compositor_changes_it() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();
    let toplevel = shell.client.toplevels().remove(0);
    assert!(toplevel.is_initial_configure_sent());
    assert!(!toplevel.has_pending_changes());
    assert_eq!(toplevel.send_pending_configure(), None);

    toplevel.with_pending_state(|state| state.size = Some((100, 120).into()));
    assert!(toplevel.has_pending_changes());
    let serial = toplevel.send_pending_configure();

    assert!(serial.is_some());
    assert!(!toplevel.has_pending_changes());
    let events = shell.events(window.toplevel);
    assert_eq!(
        events.iter().filter(|(opcode, _)| *opcode == CONFIGURE).count(),
        1
    );
    assert_eq!(events[0].1[..2], [100, 120]);
}

#[test]
fn a_state_set_to_what_it_already_was_is_not_a_change() {
    let mut shell = Shell::new();
    shell.toplevel();
    shell.client.messages();
    let toplevel = shell.client.toplevels().remove(0);

    toplevel.with_pending_state(|state| state.size = Some((800, 600).into()));

    assert!(!toplevel.has_pending_changes());
}

#[test]
fn a_toplevel_knows_its_surfaces_and_its_version() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();
    let toplevel = shell.client.toplevels().remove(0);

    assert!(toplevel.alive());
    assert_eq!(toplevel.version(), 7);
    assert_eq!(toplevel.wl_surface().id().protocol_id(), window.surface);
    assert_eq!(toplevel.xdg_toplevel().id().protocol_id(), window.toplevel);

    shell.client.send(window.toplevel, 0, &[]);
    shell.client.messages();
    assert!(!toplevel.alive());
}

#[test]
fn the_shell_lists_the_toplevels_and_finds_them() {
    let mut shell = Shell::new();
    let first = shell.toplevel();
    let second = shell.toplevel();
    shell.client.messages();

    assert_eq!(shell.client.toplevels().len(), 2);
    assert!(shell.client.shell_finds_toplevel(first.toplevel));
    assert!(shell.client.shell_finds_toplevel(second.toplevel));
    assert!(shell.client.popups().is_empty());
}

#[test]
fn the_capabilities_a_new_toplevel_starts_with_can_be_replaced() {
    let mut shell = Shell::new();
    shell
        .client
        .replace_wm_capabilities(&[WmCapabilities::Fullscreen]);

    let window = shell.toplevel();

    let events = shell.events(window.toplevel);
    let capabilities = events
        .iter()
        .find(|(opcode, _)| *opcode == WM_CAPABILITIES)
        .expect("capabilities");
    assert_eq!(capabilities.1, vec![4, WmCapabilities::Fullscreen as u32]);
}

const CONFIGURE_BOUNDS: u16 = 2;

/// What the toplevel is told when the compositor changes its pending state and sends it
fn told_after(
    shell: &mut Shell,
    window: Window,
    change: impl FnOnce(&crate::wayland::shell::xdg::ToplevelSurface),
) -> Vec<u16> {
    shell.client.messages();
    let toplevel = shell.client.toplevels().remove(0);
    change(&toplevel);
    toplevel.send_configure();
    shell
        .events(window.toplevel)
        .into_iter()
        .map(|(opcode, _)| opcode)
        .collect()
}

#[test]
fn a_configure_that_changes_only_the_size_does_not_repeat_the_bounds_or_the_capabilities() {
    let mut shell = Shell::new();
    let window = shell.toplevel();

    let told = told_after(&mut shell, window, |toplevel| {
        toplevel.with_pending_state(|state| state.size = Some((10, 20).into()));
    });

    assert_eq!(told, vec![CONFIGURE]);
}

#[test]
fn a_configure_that_changes_the_bounds_tells_them() {
    let mut shell = Shell::new();
    let window = shell.toplevel();

    let told = told_after(&mut shell, window, |toplevel| {
        toplevel.with_pending_state(|state| state.bounds = Some((640, 480).into()));
    });

    assert_eq!(told, vec![CONFIGURE_BOUNDS, CONFIGURE]);
}

#[test]
fn a_configure_that_changes_the_capabilities_tells_them() {
    let mut shell = Shell::new();
    let window = shell.toplevel();

    let told = told_after(&mut shell, window, |toplevel| {
        toplevel.with_pending_state(|state| {
            state.capabilities.replace([WmCapabilities::Maximize]);
        });
    });

    assert_eq!(told, vec![WM_CAPABILITIES, CONFIGURE]);
}

#[test]
fn toplevels_are_equal_when_they_are_the_same_surface() {
    let mut shell = Shell::new();
    shell.toplevel();
    shell.toplevel();
    let toplevels = shell.client.toplevels();

    assert!(toplevels[0] == shell.client.toplevels()[0]);
    assert!(toplevels[0] != toplevels[1]);
    assert!(toplevels[0].client() == shell.client.toplevels()[0].client());
}
