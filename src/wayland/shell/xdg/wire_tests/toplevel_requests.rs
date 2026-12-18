// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The requests of `xdg_toplevel`: what the compositor is told, and what is ignored or an error

use super::*;
use crate::wayland::{compositor::with_states, fuzz::XdgCall, wire::string_words};
use wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge;
use wayland_server::{Resource, protocol::wl_surface::WlSurface};

const SET_PARENT: u16 = 1;
const SET_TITLE: u16 = 2;
const SET_APP_ID: u16 = 3;
const SHOW_WINDOW_MENU: u16 = 4;
const MOVE: u16 = 5;
const RESIZE: u16 = 6;
const SET_MAXIMIZED: u16 = 9;
const UNSET_MAXIMIZED: u16 = 10;
const SET_FULLSCREEN: u16 = 11;
const UNSET_FULLSCREEN: u16 = 12;
const SET_MINIMIZED: u16 = 13;
const DESTROY: u16 = 0;
const INVALID_PARENT: u32 = 1;
const CONFIGURE: u16 = 0;

fn calls_after(shell: &mut Shell, count: usize) -> Vec<XdgCall> {
    shell.client.messages();
    shell.client.xdg_calls().split_off(count)
}

fn seat(shell: &Shell) -> u32 {
    shell.client.objects_of("wl_seat")[0]
}

#[test]
fn the_compositor_is_told_of_a_move_a_resize_and_a_window_menu() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let seat = seat(&shell);
    let before = shell.client.xdg_calls().len();

    shell.client.send(window.toplevel, MOVE, &[seat, 11]);
    shell.client.send(window.toplevel, RESIZE, &[seat, 12, 10]);
    shell
        .client
        .send(window.toplevel, SHOW_WINDOW_MENU, &[seat, 13, 20, (-4i32) as u32]);

    assert_eq!(
        calls_after(&mut shell, before),
        vec![
            XdgCall::Move { serial: 11 },
            XdgCall::Resize {
                serial: 12,
                edges: ResizeEdge::BottomRight
            },
            XdgCall::ShowWindowMenu {
                serial: 13,
                x: 20,
                y: -4
            },
        ]
    );
}

#[test]
fn a_resize_with_an_edge_that_does_not_exist_is_ignored() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let seat = seat(&shell);
    let before = shell.client.xdg_calls().len();

    shell.client.send(window.toplevel, RESIZE, &[seat, 12, 99]);

    assert_eq!(calls_after(&mut shell, before), vec![]);
    assert_eq!(shell.client.protocol_error(), None);
}

#[test]
fn maximizing_fullscreen_and_minimizing_are_told_and_configure_the_window() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();
    let before = shell.client.xdg_calls().len();

    shell.client.send(window.toplevel, SET_MAXIMIZED, &[]);
    assert!(
        shell
            .events(window.toplevel)
            .iter()
            .any(|(opcode, _)| *opcode == CONFIGURE)
    );
    shell.client.send(window.toplevel, UNSET_MAXIMIZED, &[]);
    shell.client.send(window.toplevel, SET_FULLSCREEN, &[0]);
    assert!(
        shell
            .events(window.toplevel)
            .iter()
            .any(|(opcode, _)| *opcode == CONFIGURE)
    );
    shell.client.send(window.toplevel, UNSET_FULLSCREEN, &[]);
    shell.client.send(window.toplevel, SET_MINIMIZED, &[]);

    assert_eq!(
        calls_after(&mut shell, before),
        vec![
            XdgCall::Maximize,
            XdgCall::Unmaximize,
            XdgCall::Fullscreen { output: false },
            XdgCall::Unfullscreen,
            XdgCall::Minimize,
        ]
    );
}

#[test]
fn fullscreen_on_an_output_tells_which() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let output = shell.client.objects_of("wl_output")[0];
    let before = shell.client.xdg_calls().len();

    shell.client.send(window.toplevel, SET_FULLSCREEN, &[output]);

    assert_eq!(
        calls_after(&mut shell, before),
        vec![XdgCall::Fullscreen { output: true }]
    );
}

#[test]
fn a_title_and_an_app_id_are_told_only_when_they_change() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let before = shell.client.xdg_calls().len();

    shell
        .client
        .send(window.toplevel, SET_TITLE, &string_words("one"));
    shell
        .client
        .send(window.toplevel, SET_TITLE, &string_words("one"));
    shell
        .client
        .send(window.toplevel, SET_TITLE, &string_words("two"));
    shell
        .client
        .send(window.toplevel, SET_APP_ID, &string_words("app"));
    shell
        .client
        .send(window.toplevel, SET_APP_ID, &string_words("app"));
    shell
        .client
        .send(window.toplevel, SET_APP_ID, &string_words("other"));

    assert_eq!(
        calls_after(&mut shell, before),
        vec![XdgCall::Title, XdgCall::Title, XdgCall::AppId, XdgCall::AppId]
    );
}

#[test]
fn the_title_and_the_app_id_are_kept() {
    let mut shell = Shell::new();
    let window = shell.toplevel();

    shell
        .client
        .send(window.toplevel, SET_TITLE, &string_words("a title"));
    shell
        .client
        .send(window.toplevel, SET_APP_ID, &string_words("an.app"));
    shell.client.messages();

    let surface = shell.client.resource::<WlSurface>(window.surface);
    let (title, app_id) = with_states(&surface, |states| {
        let role = states
            .data_map
            .get::<crate::wayland::shell::xdg::XdgToplevelSurfaceData>()
            .unwrap()
            .lock()
            .unwrap();
        (role.title.clone(), role.app_id.clone())
    });
    assert_eq!(title.as_deref(), Some("a title"));
    assert_eq!(app_id.as_deref(), Some("an.app"));
}

#[test]
fn the_parent_is_kept_told_only_when_it_changes_and_cleared_with_none() {
    let mut shell = Shell::new();
    let parent = shell.toplevel();
    let child = shell.toplevel();
    shell.client.messages();
    let before = shell.client.xdg_calls().len();
    let toplevels = shell.client.toplevels();

    shell.client.send(child.toplevel, SET_PARENT, &[parent.toplevel]);
    shell.client.send(child.toplevel, SET_PARENT, &[parent.toplevel]);
    shell.client.messages();
    assert_eq!(
        toplevels[1].parent().as_ref().map(|s| s.id()),
        Some(toplevels[0].wl_surface().id())
    );

    shell.client.send(child.toplevel, SET_PARENT, &[0]);
    shell.client.send(child.toplevel, SET_PARENT, &[0]);

    assert_eq!(
        calls_after(&mut shell, before),
        vec![XdgCall::ParentChanged, XdgCall::ParentChanged]
    );
    assert_eq!(toplevels[1].parent(), None);
}

#[test]
fn a_toplevel_cannot_be_the_parent_of_its_own_parent() {
    let mut shell = Shell::new();
    let first = shell.toplevel();
    let second = shell.toplevel();
    shell.client.send(second.toplevel, SET_PARENT, &[first.toplevel]);
    shell.client.messages();

    shell.client.send(first.toplevel, SET_PARENT, &[second.toplevel]);

    assert_eq!(
        shell.client.protocol_error(),
        Some((first.toplevel, INVALID_PARENT))
    );
}

#[test]
fn destroying_a_toplevel_tells_the_compositor_and_forgets_it() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.client.messages();
    let before = shell.client.xdg_calls().len();

    shell.client.send(window.toplevel, DESTROY, &[]);

    assert_eq!(calls_after(&mut shell, before), vec![XdgCall::ToplevelDestroyed]);
    assert!(shell.client.toplevels().is_empty());
}
