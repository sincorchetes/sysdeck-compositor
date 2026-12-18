// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_pointer_gestures_v1` through a fake client: swipe, pinch and hold, begun, updated and ended by the
//! compositor

use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

const GET_SWIPE: u16 = 0;
const GET_PINCH: u16 = 1;
const RELEASE: u16 = 2;
const GET_HOLD: u16 = 3;
const OBJECT_DESTROY: u16 = 0;
const BEGIN: u16 = 0;
const UPDATE: u16 = 1;
const SWIPE_END: u16 = 2;
const HOLD_END: u16 = 1;

/// The number a position is on the wire: a fixed point with 8 bits of fraction
fn fixed(value: u32) -> u32 {
    value * 256
}

/// A client with a pointer over a surface, and the three gestures of the pointer
struct Gestures {
    client: FuzzClient,
    surface: u32,
    swipe: u32,
    pinch: u32,
    hold: u32,
}

impl Gestures {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let seat = client.objects_of("wl_seat")[0];
        let manager = client.objects_of("zwp_pointer_gestures_v1")[0];
        let pointer = client.make(seat, 0, &[], &[]);
        let swipe = client.make(manager, GET_SWIPE, &[], &[pointer]);
        let pinch = client.make(manager, GET_PINCH, &[], &[pointer]);
        let hold = client.make(manager, GET_HOLD, &[], &[pointer]);
        let surface = client.new_surface();
        client.pointer_moves(surface, 5.0, 5.0);
        client.messages();
        Self {
            client,
            surface,
            swipe,
            pinch,
            hold,
        }
    }

    fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }
}

#[test]
fn a_swipe_begins_updates_and_ends() {
    let mut g = Gestures::new();

    g.client.swipe_begin(70, 3);
    g.client.swipe_update(2.0, -3.0);
    g.client.swipe_end(71, false);

    assert_eq!(
        g.events(g.swipe),
        vec![
            (BEGIN, vec![70, 11, g.surface, 3]),
            (UPDATE, vec![11, fixed(2), (-3i32 * 256) as u32]),
            (SWIPE_END, vec![71, 11, 0]),
        ]
    );
}

#[test]
fn a_swipe_that_is_cancelled_says_so() {
    let mut g = Gestures::new();
    g.client.swipe_begin(70, 3);
    g.client.messages();

    g.client.swipe_end(71, true);

    assert_eq!(g.events(g.swipe), vec![(SWIPE_END, vec![71, 11, 1])]);
}

#[test]
fn an_update_or_an_end_with_no_swipe_going_on_is_not_told() {
    let mut g = Gestures::new();

    g.client.swipe_update(1.0, 1.0);
    g.client.swipe_end(70, false);

    assert_eq!(g.events(g.swipe), vec![]);
}

#[test]
fn a_swipe_that_begins_again_cancels_the_one_going_on() {
    let mut g = Gestures::new();
    g.client.swipe_begin(70, 3);
    g.client.messages();

    g.client.swipe_begin(72, 4);

    assert_eq!(
        g.events(g.swipe),
        vec![(SWIPE_END, vec![72, 11, 1]), (BEGIN, vec![72, 11, g.surface, 4])]
    );
}

#[test]
fn the_scale_of_a_client_multiplies_what_a_swipe_moves() {
    let mut g = Gestures::new();
    g.client.compositor_client_state().set_client_scale(2.0);
    g.client.swipe_begin(70, 3);
    g.client.messages();

    g.client.swipe_update(2.0, 3.0);

    assert_eq!(g.events(g.swipe), vec![(UPDATE, vec![11, fixed(4), fixed(6)])]);
}

#[test]
fn a_pinch_begins_updates_and_ends() {
    let mut g = Gestures::new();

    g.client.pinch_begin(70, 2);
    g.client.pinch_update(1.0, 2.0, 1.5, 10.0);
    g.client.pinch_end(71, true);

    assert_eq!(
        g.events(g.pinch),
        vec![
            (BEGIN, vec![70, 11, g.surface, 2]),
            (UPDATE, vec![11, fixed(1), fixed(2), 384, fixed(10)]),
            (SWIPE_END, vec![71, 11, 1]),
        ]
    );
}

#[test]
fn a_pinch_with_none_going_on_is_not_told_and_one_that_begins_again_cancels() {
    let mut g = Gestures::new();
    g.client.pinch_update(1.0, 1.0, 1.0, 0.0);
    g.client.pinch_end(70, false);
    assert_eq!(g.events(g.pinch), vec![]);

    g.client.pinch_begin(70, 2);
    g.client.pinch_begin(71, 3);

    let events = g.events(g.pinch);
    assert_eq!(events[1], (SWIPE_END, vec![71, 11, 1]));
    assert_eq!(events.len(), 3);
}

#[test]
fn the_scale_of_a_client_multiplies_what_a_pinch_moves() {
    let mut g = Gestures::new();
    g.client.compositor_client_state().set_client_scale(2.0);
    g.client.pinch_begin(70, 2);
    g.client.messages();

    g.client.pinch_update(1.0, 2.0, 1.0, 0.0);

    assert_eq!(
        g.events(g.pinch),
        vec![(UPDATE, vec![11, fixed(2), fixed(4), 256, 0])]
    );
}

#[test]
fn a_hold_begins_and_ends() {
    let mut g = Gestures::new();

    g.client.hold_begin(70, 2);
    g.client.hold_end(71, false);

    assert_eq!(
        g.events(g.hold),
        vec![(BEGIN, vec![70, 11, g.surface, 2]), (HOLD_END, vec![71, 11, 0])]
    );
}

#[test]
fn a_hold_that_is_cancelled_or_not_going_on_or_begun_again() {
    let mut g = Gestures::new();
    g.client.hold_end(70, false);
    assert_eq!(g.events(g.hold), vec![]);

    g.client.hold_begin(70, 2);
    g.client.hold_end(71, true);
    let events = g.events(g.hold);
    assert_eq!(events[1], (HOLD_END, vec![71, 11, 1]));

    g.client.hold_begin(72, 2);
    g.client.hold_begin(73, 3);
    let events = g.events(g.hold);
    assert_eq!(events[1], (HOLD_END, vec![73, 11, 1]));
}

#[test]
fn a_pointer_that_leaves_cancels_every_gesture_going_on() {
    let mut g = Gestures::new();
    g.client.swipe_begin(70, 3);
    g.client.pinch_begin(71, 2);
    g.client.hold_begin(72, 2);
    g.client.messages();

    g.client.pointer_leaves();

    let messages = g.client.messages();
    assert_eq!(events_in(&messages, g.swipe), vec![(SWIPE_END, vec![2, 1, 1])]);
    assert_eq!(events_in(&messages, g.pinch), vec![(SWIPE_END, vec![2, 1, 1])]);
    assert_eq!(events_in(&messages, g.hold), vec![(HOLD_END, vec![2, 1, 1])]);
}

#[test]
fn a_pointer_that_leaves_with_no_gesture_going_on_tells_nothing() {
    let mut g = Gestures::new();

    g.client.pointer_leaves();

    let messages = g.client.messages();
    assert_eq!(events_in(&messages, g.swipe), vec![]);
    assert_eq!(events_in(&messages, g.pinch), vec![]);
    assert_eq!(events_in(&messages, g.hold), vec![]);
}

#[test]
fn a_destroyed_gesture_is_told_nothing_more() {
    let mut g = Gestures::new();
    for gesture in [g.swipe, g.pinch, g.hold] {
        g.client.send(gesture, OBJECT_DESTROY, &[]);
    }
    g.client.messages();

    g.client.swipe_begin(70, 3);
    g.client.pinch_begin(71, 2);
    g.client.hold_begin(72, 2);

    assert_eq!(g.client.protocol_error(), None);
    let messages = g.client.messages();
    assert_eq!(events_in(&messages, g.swipe), vec![]);
}

#[test]
fn the_gestures_manager_can_be_released() {
    let mut g = Gestures::new();
    let manager = g.client.objects_of("zwp_pointer_gestures_v1")[0];

    g.client.send(manager, RELEASE, &[]);
    g.client.messages();

    assert_eq!(g.client.protocol_error(), None);
}
