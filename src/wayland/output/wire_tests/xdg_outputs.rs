// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zxdg_output_v1`: the logical position and size of an output, and how they follow its changes

use super::*;
use crate::{
    output::{Mode, Scale},
    utils::Transform,
    wayland::wire::string_of,
};
use wayland_protocols::xdg::xdg_output::zv1::server::zxdg_output_v1::ZxdgOutputV1;

const LOGICAL_POSITION: u16 = 0;
const LOGICAL_SIZE: u16 = 1;
const XDG_DONE: u16 = 2;
const XDG_NAME: u16 = 3;
const XDG_DESCRIPTION: u16 = 4;

/// A `zxdg_output_v1` of the output at a version of the manager
fn xdg_output(screen: &mut Screen, version: u32) -> (u32, u32) {
    let manager = screen.client.bind_global_at("zxdg_output_manager_v1", version);
    let output = screen.output_at(4);
    let xdg = screen.client.make(manager, GET_XDG_OUTPUT, &[], &[output]);
    screen.client.messages();
    (xdg, output)
}

#[test]
fn a_new_xdg_output_tells_the_position_the_size_and_the_name() {
    let mut screen = Screen::new();
    let manager = screen.client.bind_global_at("zxdg_output_manager_v1", 3);
    let output = screen.output_at(4);

    let xdg = screen.client.make(manager, GET_XDG_OUTPUT, &[], &[output]);

    let messages = screen.client.messages();
    let events = events_in(&messages, xdg);
    assert_eq!(
        opcodes(&events),
        vec![LOGICAL_POSITION, LOGICAL_SIZE, XDG_NAME, XDG_DESCRIPTION]
    );
    assert_eq!(events[0].1, vec![0, 0]);
    assert_eq!(events[1].1, vec![1920, 1080]);
    assert_eq!(string_of(&events[2].1), "fuzz-0");
    assert_eq!(events_in(&messages, output), vec![(DONE, vec![])]);
}

#[test]
fn an_old_xdg_output_has_no_name_but_a_done() {
    let mut screen = Screen::new();
    let manager = screen.client.bind_global_at("zxdg_output_manager_v1", 1);
    let output = screen.output_at(4);

    let xdg = screen.client.make(manager, GET_XDG_OUTPUT, &[], &[output]);

    assert_eq!(
        opcodes(&screen.events(xdg)),
        vec![LOGICAL_POSITION, LOGICAL_SIZE, XDG_DONE]
    );
}

#[test]
fn a_version_two_xdg_output_has_the_name_and_the_done() {
    let mut screen = Screen::new();
    let manager = screen.client.bind_global_at("zxdg_output_manager_v1", 2);
    let output = screen.output_at(4);

    let xdg = screen.client.make(manager, GET_XDG_OUTPUT, &[], &[output]);

    assert_eq!(
        opcodes(&screen.events(xdg)),
        vec![
            LOGICAL_POSITION,
            LOGICAL_SIZE,
            XDG_NAME,
            XDG_DESCRIPTION,
            XDG_DONE
        ]
    );
}

#[test]
fn the_logical_size_follows_the_scale_and_the_position_follows_the_location() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 3);

    screen
        .client
        .output()
        .change_current_state(None, None, Some(Scale::Integer(2)), Some((10, 20).into()));

    let events = screen.events(xdg);
    assert!(events.contains(&(LOGICAL_SIZE, vec![960, 540])));
    assert!(events.contains(&(LOGICAL_POSITION, vec![10, 20])));
}

#[test]
fn a_new_mode_changes_the_logical_size_and_not_the_position() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 3);

    screen.client.output().change_current_state(
        Some(Mode {
            size: (2560, 1440).into(),
            refresh: 60000,
        }),
        None,
        None,
        None,
    );

    assert_eq!(screen.events(xdg), vec![(LOGICAL_SIZE, vec![2560, 1440])]);
}

#[test]
fn a_turned_output_swaps_the_logical_size() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 3);

    screen
        .client
        .output()
        .change_current_state(None, Some(Transform::_90), None, None);

    assert_eq!(screen.events(xdg), vec![(LOGICAL_SIZE, vec![1080, 1920])]);
}

#[test]
fn a_change_that_touches_neither_tells_nothing_to_a_new_xdg_output() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 3);

    screen
        .client
        .output()
        .change_current_state(None, None, None, None);

    assert_eq!(screen.events(xdg), vec![]);
}

#[test]
fn an_old_xdg_output_gets_a_done_after_each_change() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 1);

    screen
        .client
        .output()
        .change_current_state(None, None, None, Some((1, 1).into()));

    assert_eq!(opcodes(&screen.events(xdg)), vec![LOGICAL_POSITION, XDG_DONE]);
}

#[test]
fn the_scale_of_a_client_multiplies_the_logical_size_and_the_position() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 3);
    screen.client.compositor_client_state().set_client_scale(2.0);

    screen
        .client
        .output()
        .change_current_state(None, None, None, Some((10, 20).into()));

    let events = screen.events(xdg);
    assert!(events.contains(&(LOGICAL_SIZE, vec![3840, 2160])));
    assert!(events.contains(&(LOGICAL_POSITION, vec![20, 40])));
}

#[test]
fn the_output_knows_its_xdg_outputs_and_forgets_the_destroyed_ones() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 3);
    let resource = screen.client.resource::<ZxdgOutputV1>(xdg);
    assert!(screen.client.output().owns_xdg_output(&resource));

    screen.client.send(xdg, 0, &[]);
    screen.client.messages();

    assert!(!screen.client.output().owns_xdg_output(&resource));
}

#[test]
fn the_manager_can_be_destroyed() {
    let mut screen = Screen::new();
    let (xdg, _) = xdg_output(&mut screen, 3);
    let manager = screen.client.objects_of("zxdg_output_manager_v1")[0];
    let _ = xdg;

    screen.client.send(manager, 0, &[]);
    screen.client.messages();

    assert_eq!(screen.client.protocol_error(), None);
}
