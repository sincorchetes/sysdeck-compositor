// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn a_new_pinch_has_no_change() {
    let state = PinchGestureState::default();

    assert_eq!((state.scale, state.rotation), (1.0, 0.0));
    assert_eq!((state.pan.x, state.pan.y), (0.0, 0.0));
}

#[test]
fn a_rotation_counterclockwise_is_taken_off_the_total() {
    let mut state = PinchGestureState::default();

    state.push_rotation(10.0);
    state.push_rotation(-4.0);

    assert_eq!(state.rotation, -6.0);
}

#[test]
fn the_pans_are_added_on_each_axis() {
    let mut state = PinchGestureState::default();

    state.push_pan((1.0, 2.0).into());
    state.push_pan((3.0, 5.0).into());

    assert_eq!((state.pan.x, state.pan.y), (4.0, 7.0));
}

#[test]
fn a_scale_that_is_not_a_number_is_left_out() {
    let mut state = PinchGestureState::default();

    state.push_scale(0.5);
    state.push_scale(f64::NAN);
    state.push_scale(f64::INFINITY);
    state.push_scale(-0.25);

    assert_eq!(state.scale, 1.25);
}

#[test]
fn taking_what_is_pending_gives_the_rotation_and_pan_and_clears_them() {
    let mut state = PinchGestureState::default();
    state.push_rotation(2.0);
    state.push_pan((6.0, 7.0).into());
    state.push_scale(0.5);

    let (rotation, pan) = state.take_pending();

    assert_eq!((rotation, pan.x, pan.y), (-2.0, 6.0, 7.0));
    assert_eq!((state.rotation, state.pan.x, state.pan.y), (0.0, 0.0, 0.0));
    assert_eq!(state.scale, 1.5, "the scale is not pending");
    assert_eq!(state.take_pending().0, 0.0);
}

#[test]
fn a_reset_goes_back_to_the_start() {
    let mut state = PinchGestureState::default();
    state.push_rotation(2.0);
    state.push_pan((6.0, 7.0).into());
    state.push_scale(0.5);

    state.reset();

    assert_eq!((state.scale, state.rotation), (1.0, 0.0));
    assert_eq!((state.pan.x, state.pan.y), (0.0, 0.0));
}
