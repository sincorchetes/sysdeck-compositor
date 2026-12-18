// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_touch`: fingers down, moving and up, as the client is told

use super::*;

const DOWN: u16 = 0;
const UP: u16 = 1;
const MOTION: u16 = 2;
const FRAME: u16 = 3;
const CANCEL: u16 = 4;
const SHAPE: u16 = 5;
const ORIENTATION: u16 = 6;

/// A client with a touch and a surface
fn touching() -> (Desk, u32, u32) {
    let mut desk = Desk::new();
    let touch = desk.touch();
    let surface = desk.surface();
    desk.client.messages();
    (desk, touch, surface)
}

#[test]
fn a_finger_goes_down_moves_and_goes_up() {
    let (mut desk, touch, surface) = touching();

    desk.client.touch_down(surface, 3, 5.0, 6.0, 50);
    desk.client.touch_moves(surface, 3, 7.0, 8.0);
    desk.client.touch_up(3, 51);

    assert_eq!(
        desk.events(touch),
        vec![
            (DOWN, vec![50, 5, surface, 3, fixed(5), fixed(6)]),
            (MOTION, vec![8, 3, fixed(7), fixed(8)]),
            (UP, vec![51, 6, 3]),
        ]
    );
}

#[test]
fn a_frame_ends_a_group_of_events() {
    let (mut desk, touch, surface) = touching();
    desk.client.touch_down(surface, 0, 5.0, 6.0, 50);
    desk.client.messages();

    desk.client.touch_frame();

    assert_eq!(desk.events(touch), vec![(FRAME, vec![])]);
}

#[test]
fn a_cancel_tells_the_client_and_forgets_the_fingers() {
    let (mut desk, touch, surface) = touching();
    desk.client.touch_down(surface, 0, 5.0, 6.0, 50);
    desk.client.messages();

    desk.client.touch_cancel();
    assert_eq!(desk.events(touch), vec![(CANCEL, vec![])]);

    let late = desk.touch();
    assert_eq!(desk.events(late), vec![]);
}

#[test]
fn the_shape_and_the_orientation_of_a_finger_are_told() {
    let (mut desk, touch, surface) = touching();
    desk.client.touch_down(surface, 2, 5.0, 6.0, 50);
    desk.client.messages();

    desk.client.touch_shape_and_orientation(2, 4.0, 2.0, 90.0);

    assert_eq!(
        desk.events(touch),
        vec![
            (SHAPE, vec![2, fixed(4), fixed(2)]),
            (ORIENTATION, vec![2, fixed(90)]),
        ]
    );
}

#[test]
fn the_position_of_a_client_with_a_scale_is_multiplied_by_it() {
    let (mut desk, touch, surface) = touching();
    desk.client.compositor_client_state().set_client_scale(2.0);

    desk.client.touch_down(surface, 0, 5.0, 6.0, 50);
    desk.client.touch_moves(surface, 0, 1.0, 2.0);

    assert_eq!(
        desk.events(touch),
        vec![
            (DOWN, vec![50, 5, surface, 0, fixed(10), fixed(12)]),
            (MOTION, vec![8, 0, fixed(2), fixed(4)]),
        ]
    );
}

#[test]
fn a_touch_made_while_a_finger_is_down_is_told_of_it_at_once() {
    let (mut desk, _, surface) = touching();
    desk.client.touch_down(surface, 4, 5.0, 6.0, 50);
    desk.client.messages();

    let late = desk.touch();

    let events = desk.events(late);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].0, DOWN);
    assert_eq!(events[0].1[0], 50);
    assert_eq!(events[0].1[2..], [surface, 4, fixed(5), fixed(6)]);
    assert_eq!(events[1], (FRAME, vec![]));
}

#[test]
fn a_finger_that_went_up_is_not_told_to_a_touch_made_later() {
    let (mut desk, _, surface) = touching();
    desk.client.touch_down(surface, 4, 5.0, 6.0, 50);
    desk.client.touch_up(4, 51);
    desk.client.messages();

    let late = desk.touch();

    assert_eq!(desk.events(late), vec![]);
}

#[test]
fn a_released_touch_is_told_nothing_more() {
    let (mut desk, touch, surface) = touching();
    desk.client.send(touch, TOUCH_RELEASE, &[]);
    desk.client.messages();

    desk.client.touch_down(surface, 0, 5.0, 6.0, 50);

    assert_eq!(desk.events(touch), vec![]);
    assert_eq!(desk.client.touches_of_client(touch), (false, 0));
}

#[test]
fn the_touch_api_finds_the_touches_of_a_client() {
    let (desk, touch, _) = touching();

    assert_eq!(desk.client.touches_of_client(touch), (true, 1));
}

#[test]
fn a_touch_made_while_a_finger_is_down_on_a_surface_not_at_the_origin_is_told_the_place_inside() {
    let (mut desk, _, surface) = touching();
    desk.client
        .touch_down_over(surface, (10.0, 20.0), 1, (15.0, 26.0));
    desk.client.messages();

    let late = desk.touch();

    let events = desk.events(late);
    assert_eq!(events[0].1[2..], [surface, 1, fixed(5), fixed(6)]);
}

#[test]
fn a_frame_that_was_already_sent_is_not_sent_again() {
    let (mut desk, touch, surface) = touching();
    desk.client.touch_down(surface, 0, 5.0, 6.0, 50);
    desk.client.touch_frame();
    desk.client.messages();

    desk.client.touch_frame();

    assert_eq!(desk.events(touch), vec![]);
}
