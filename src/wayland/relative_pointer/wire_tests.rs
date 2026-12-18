// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_relative_pointer_manager_v1` through a fake client

use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

const MANAGER_DESTROY: u16 = 0;
const GET_RELATIVE_POINTER: u16 = 1;
const OBJECT_DESTROY: u16 = 0;
const RELATIVE_MOTION: u16 = 0;

/// The number a position is on the wire: a fixed point with 8 bits of fraction
fn fixed(value: u32) -> u32 {
    value * 256
}

/// A client with a pointer, a relative pointer and a surface the pointer is over
fn relative() -> (FuzzClient, u32, u32, u32) {
    let mut client = FuzzClient::new();
    let seat = client.objects_of("wl_seat")[0];
    let manager = client.objects_of("zwp_relative_pointer_manager_v1")[0];
    let pointer = client.make(seat, 0, &[], &[]);
    let relative = client.make(manager, GET_RELATIVE_POINTER, &[], &[pointer]);
    let surface = client.new_surface();
    client.pointer_moves(surface, 5.0, 5.0);
    client.messages();
    (client, relative, surface, manager)
}

#[test]
fn a_relative_motion_is_told_with_the_time_in_two_words_and_both_deltas() {
    let (mut client, relative, surface, _) = relative();

    client.relative_motion(surface, (2.0, -3.0), (4.0, 5.0), (7u64 << 32) | 9);

    let events = events_in(&client.messages(), relative);
    assert_eq!(
        events,
        vec![(
            RELATIVE_MOTION,
            vec![7, 9, fixed(2), (-3i32 * 256) as u32, fixed(4), fixed(5)]
        )]
    );
}

#[test]
fn the_scale_of_a_client_multiplies_the_delta_and_not_the_one_without_acceleration() {
    let (mut client, relative, surface, _) = relative();
    client.compositor_client_state().set_client_scale(2.0);

    client.relative_motion(surface, (2.0, 3.0), (4.0, 5.0), 1);

    let events = events_in(&client.messages(), relative);
    assert_eq!(
        events,
        vec![(
            RELATIVE_MOTION,
            vec![0, 1, fixed(4), fixed(6), fixed(4), fixed(5)]
        )]
    );
}

#[test]
fn a_destroyed_relative_pointer_is_told_nothing_more() {
    let (mut client, relative, surface, _) = relative();
    client.send(relative, OBJECT_DESTROY, &[]);
    client.messages();

    client.relative_motion(surface, (2.0, 3.0), (4.0, 5.0), 1);

    assert_eq!(events_in(&client.messages(), relative), vec![]);
    assert_eq!(client.protocol_error(), None);
}

#[test]
fn the_manager_can_be_destroyed() {
    let (mut client, _, _, manager) = relative();

    client.send(manager, MANAGER_DESTROY, &[]);
    client.messages();

    assert_eq!(client.protocol_error(), None);
}
