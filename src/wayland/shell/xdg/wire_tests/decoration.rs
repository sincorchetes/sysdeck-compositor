// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zxdg_decoration_manager_v1` and `zxdg_toplevel_decoration_v1`: who draws the borders of a window

use super::*;
use crate::wayland::fuzz::XdgCall;
use wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;

const GET_TOPLEVEL_DECORATION: u16 = 1;
const DECORATION_DESTROY: u16 = 0;
const SET_MODE: u16 = 1;
const UNSET_MODE: u16 = 2;
const CLIENT_SIDE: u32 = 1;
const SERVER_SIDE: u32 = 2;
const ALREADY_CONSTRUCTED: u32 = 1;
const ORPHANED: u32 = 2;
const INVALID_MODE: u32 = 3;
const COMMIT: u16 = 6;

fn manager(shell: &Shell) -> u32 {
    shell.client.objects_of("zxdg_decoration_manager_v1")[0]
}

fn decorate(shell: &mut Shell, window: Window) -> u32 {
    let manager = manager(shell);
    shell
        .client
        .make(manager, GET_TOPLEVEL_DECORATION, &[], &[window.toplevel])
}

fn count(shell: &Shell, wanted: &XdgCall) -> usize {
    shell
        .client
        .xdg_calls()
        .iter()
        .filter(|call| *call == wanted)
        .count()
}

#[test]
fn a_new_decoration_is_told_to_the_compositor_and_gets_a_mode() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();

    let decoration = decorate(&mut shell, window);

    assert_eq!(count(&shell, &XdgCall::NewDecoration), 1);
    assert_eq!(shell.events(decoration), vec![(CONFIGURE, vec![SERVER_SIDE])]);
}

#[test]
fn a_toplevel_cannot_have_two_decorations() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let manager = manager(&shell);
    decorate(&mut shell, window);
    shell.client.messages();

    decorate(&mut shell, window);

    assert_eq!(
        shell.client.protocol_error(),
        Some((manager, ALREADY_CONSTRUCTED))
    );
}

#[test]
fn a_mode_that_the_client_asks_for_is_told_to_the_compositor_and_configured() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let decoration = decorate(&mut shell, window);
    shell.client.messages();

    shell.client.send(decoration, SET_MODE, &[CLIENT_SIDE]);

    assert_eq!(count(&shell, &XdgCall::RequestMode(Mode::ClientSide)), 1);
    assert!(shell.events(decoration).contains(&(CONFIGURE, vec![CLIENT_SIDE])));
}

#[test]
fn a_mode_that_does_not_exist_is_a_protocol_error() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let decoration = decorate(&mut shell, window);
    shell.client.messages();

    shell.client.send(decoration, SET_MODE, &[99]);

    assert_eq!(shell.client.protocol_error(), Some((decoration, INVALID_MODE)));
}

#[test]
fn unsetting_the_mode_is_told_to_the_compositor_and_falls_back_to_the_client_side() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let decoration = decorate(&mut shell, window);
    shell.client.messages();

    shell.client.send(decoration, UNSET_MODE, &[]);

    assert_eq!(count(&shell, &XdgCall::UnsetMode), 1);
    assert!(shell.events(decoration).contains(&(CONFIGURE, vec![CLIENT_SIDE])));
}

#[test]
fn the_compositor_hears_of_a_destroyed_decoration_when_the_toplevel_commits() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let decoration = decorate(&mut shell, window);
    shell.client.messages();

    shell.client.send(decoration, DECORATION_DESTROY, &[]);
    shell.client.messages();
    assert_eq!(count(&shell, &XdgCall::DecorationDestroyed), 0);

    shell.client.send(window.surface, COMMIT, &[]);
    shell.client.messages();

    assert_eq!(count(&shell, &XdgCall::DecorationDestroyed), 1);
}

#[test]
fn a_decoration_made_again_before_the_commit_is_the_same_decoration() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let first = decorate(&mut shell, window);
    shell.client.send(first, DECORATION_DESTROY, &[]);
    shell.client.messages();

    decorate(&mut shell, window);
    shell.client.send(window.surface, COMMIT, &[]);
    shell.client.messages();

    assert_eq!(count(&shell, &XdgCall::NewDecoration), 1);
    assert_eq!(count(&shell, &XdgCall::DecorationDestroyed), 0);
}

#[test]
fn a_decoration_made_after_the_destroy_was_committed_is_a_new_one() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let first = decorate(&mut shell, window);
    shell.client.send(first, DECORATION_DESTROY, &[]);
    shell.client.send(window.surface, COMMIT, &[]);
    shell.client.messages();

    decorate(&mut shell, window);
    shell.client.messages();

    assert_eq!(count(&shell, &XdgCall::NewDecoration), 2);
}

#[test]
fn a_decoration_destroyed_and_committed_asks_for_its_mode_again_in_the_next_configure() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let first = decorate(&mut shell, window);
    shell.client.send(first, DECORATION_DESTROY, &[]);
    shell.client.send(window.surface, COMMIT, &[]);
    shell.client.messages();

    let second = decorate(&mut shell, window);

    assert_eq!(shell.events(second), vec![(CONFIGURE, vec![SERVER_SIDE])]);
}

#[test]
fn a_decoration_that_outlives_its_toplevel_is_a_protocol_error() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let decoration = decorate(&mut shell, window);
    shell.client.messages();

    shell.client.send(window.toplevel, 0, &[]);

    assert_eq!(shell.client.protocol_error(), Some((decoration, ORPHANED)));
}

#[test]
fn a_decoration_of_a_toplevel_that_is_gone_is_a_protocol_error() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let manager = manager(&shell);
    shell.client.send(window.toplevel, 0, &[]);
    shell.client.messages();

    shell
        .client
        .make(manager, GET_TOPLEVEL_DECORATION, &[], &[window.toplevel]);

    assert!(shell.client.protocol_error().is_some());
}

#[test]
fn the_decoration_manager_can_be_destroyed() {
    let mut shell = Shell::new();
    let manager = manager(&shell);

    shell.client.send(manager, 0, &[]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    assert!(shell.client.objects_of("zxdg_decoration_manager_v1").is_empty());
}
