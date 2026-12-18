// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_output`: what a client is told when it binds and when the compositor changes the output

use super::*;
use crate::{
    output::{Mode, Scale},
    utils::Transform,
    wayland::wire::{string_of, string_words},
};
use wayland_server::protocol::{wl_output::WlOutput, wl_surface::WlSurface};

const ENTER: u16 = 0;
const LEAVE: u16 = 1;

/// What a surface is told for each `wl_output` the client has: the one it had at the start and the new ones
fn on_every_output(screen: &Screen, opcode: u16) -> Vec<(u16, Vec<u32>)> {
    screen
        .client
        .objects_of("wl_output")
        .into_iter()
        .map(|id| (opcode, vec![id]))
        .collect()
}

fn mode(width: i32, height: i32) -> Mode {
    Mode {
        size: (width, height).into(),
        refresh: 144000,
    }
}

#[test]
fn binding_tells_the_geometry_the_mode_the_name_and_the_scale() {
    let mut screen = Screen::new();
    let output = screen.client.bind_global_at("wl_output", 4);

    let events = screen.events(output);

    assert_eq!(
        opcodes(&events),
        vec![GEOMETRY, MODE, NAME, DESCRIPTION, SCALE, DONE]
    );
    let geometry = &events[0].1;
    assert_eq!(geometry[..4], [0, 0, 200, 150]);
    assert_eq!(
        &geometry[4..],
        [&[0u32][..], &string_words("fuzz"), &string_words("fuzz"), &[0]].concat()
    );
    assert_eq!(events[1].1, vec![CURRENT, 1920, 1080, 60000]);
    assert_eq!(string_of(&events[2].1), "fuzz-0");
    assert_eq!(events[4].1, vec![1]);
}

#[test]
fn an_old_client_is_told_less() {
    for (version, expected) in [
        (1, vec![GEOMETRY, MODE]),
        (2, vec![GEOMETRY, MODE, SCALE, DONE]),
        (3, vec![GEOMETRY, MODE, SCALE, DONE]),
    ] {
        let mut screen = Screen::new();
        let output = screen.client.bind_global_at("wl_output", version);

        assert_eq!(opcodes(&screen.events(output)), expected, "version {version}");
    }
}

#[test]
fn a_new_mode_is_told_as_the_current_one() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);

    screen
        .client
        .output()
        .change_current_state(Some(mode(2560, 1440)), None, None, None);

    let events = screen.events(output);
    assert_eq!(
        events,
        vec![(MODE, vec![CURRENT, 2560, 1440, 144000]), (DONE, vec![])]
    );
}

#[test]
fn a_new_location_or_transform_tells_the_geometry_again() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);

    screen
        .client
        .output()
        .change_current_state(None, None, None, Some((30, 40).into()));
    let moved = screen.events(output);
    screen
        .client
        .output()
        .change_current_state(None, Some(Transform::_90), None, None);
    let turned = screen.events(output);

    assert_eq!(opcodes(&moved), vec![GEOMETRY, DONE]);
    assert_eq!(moved[0].1[..2], [30, 40]);
    assert_eq!(opcodes(&turned), vec![GEOMETRY, DONE]);
    assert_eq!(turned[0].1.last(), Some(&1));
}

#[test]
fn a_new_scale_is_told_alone() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);

    screen
        .client
        .output()
        .change_current_state(None, None, Some(Scale::Integer(3)), None);

    assert_eq!(screen.events(output), vec![(SCALE, vec![3]), (DONE, vec![])]);
}

#[test]
fn a_change_that_changes_nothing_only_ends_the_group() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);

    screen
        .client
        .output()
        .change_current_state(None, None, None, None);

    assert_eq!(screen.events(output), vec![(DONE, vec![])]);
}

#[test]
fn a_client_of_version_one_is_told_of_a_change_without_a_scale_or_a_done() {
    let mut screen = Screen::new();
    let output = screen.output_at(1);

    screen.client.output().change_current_state(
        Some(mode(2560, 1440)),
        None,
        Some(Scale::Integer(2)),
        Some((1, 2).into()),
    );

    assert_eq!(opcodes(&screen.events(output)), vec![MODE, GEOMETRY]);
}

#[test]
fn the_scale_of_a_client_divides_the_scale_it_is_told() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);
    screen.client.compositor_client_state().set_client_scale(2.0);

    screen
        .client
        .output()
        .change_current_state(None, None, Some(Scale::Integer(4)), None);

    assert_eq!(screen.events(output), vec![(SCALE, vec![2]), (DONE, vec![])]);
}

#[test]
fn a_change_of_the_scale_of_a_client_is_told_at_the_next_change() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);
    screen
        .client
        .output()
        .change_current_state(None, None, Some(Scale::Integer(4)), None);
    screen.client.messages();
    screen.client.compositor_client_state().set_client_scale(2.0);

    screen
        .client
        .output()
        .change_current_state(None, None, None, None);

    assert_eq!(screen.events(output), vec![(SCALE, vec![2]), (DONE, vec![])]);
    screen
        .client
        .output()
        .change_current_state(None, None, None, None);
    assert_eq!(screen.events(output), vec![(DONE, vec![])]);
}

#[test]
fn a_surface_that_enters_the_output_is_told_so_once() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);
    let surface = screen.client.new_surface();
    let server = screen.client.resource::<WlSurface>(surface);

    screen.client.output().enter(&server);
    screen.client.output().enter(&server);

    assert_eq!(screen.events(surface), on_every_output(&screen, ENTER));
    let _ = output;
}

#[test]
fn a_surface_that_leaves_the_output_is_told_so_once() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);
    let surface = screen.client.new_surface();
    let server = screen.client.resource::<WlSurface>(surface);
    screen.client.output().leave(&server);
    assert_eq!(screen.events(surface), vec![]);
    screen.client.output().enter(&server);
    screen.client.messages();

    screen.client.output().leave(&server);
    screen.client.output().leave(&server);

    assert_eq!(screen.events(surface), on_every_output(&screen, LEAVE));
    let _ = output;
}

#[test]
fn every_surface_leaves_when_the_output_is_gone() {
    let mut screen = Screen::new();
    let output = screen.output_at(4);
    let first = screen.client.new_surface();
    let second = screen.client.new_surface();
    for id in [first, second] {
        let server = screen.client.resource::<WlSurface>(id);
        screen.client.output().enter(&server);
    }
    screen.client.messages();

    screen.client.output().leave_all();

    let messages = screen.client.messages();
    let expected = on_every_output(&screen, LEAVE);
    assert_eq!(events_in(&messages, first), expected);
    assert_eq!(events_in(&messages, second), expected);
    let _ = output;
}

#[test]
fn a_client_that_binds_later_is_told_of_the_surfaces_already_on_the_output() {
    let mut screen = Screen::new();
    let surface = screen.client.new_surface();
    let server = screen.client.resource::<WlSurface>(surface);
    screen.client.output().enter(&server);
    screen.client.messages();

    let output = screen.client.bind_global_at("wl_output", 4);

    let messages = screen.client.messages();
    assert_eq!(events_in(&messages, surface), vec![(ENTER, vec![output])]);
}

#[test]
fn the_output_knows_the_resources_of_a_client() {
    let mut screen = Screen::new();
    let output_id = screen.output_at(4);
    let resource = screen.client.resource::<WlOutput>(output_id);
    let output = screen.client.output();

    assert!(output.owns(&resource));
    assert_eq!(output.client_outputs(&screen.client.client_handle()).count(), 2);
    assert!(crate::output::Output::from_resource(&resource).is_some());

    screen.client.send(output_id, RELEASE, &[]);
    screen.client.messages();
    assert!(!output.owns(&resource));
    assert_eq!(output.client_outputs(&screen.client.client_handle()).count(), 1);
}
