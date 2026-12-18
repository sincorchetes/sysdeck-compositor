// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_pointer` scrolling: axes, steps, stops and what an older client is told instead

use super::{pointer::*, *};
use crate::{
    backend::input::{Axis, AxisRelativeDirection, AxisSource},
    input::pointer::AxisFrame,
};

#[test]
fn scrolling_tells_the_source_the_value_and_the_direction() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .source(AxisSource::Finger)
            .value(Axis::Vertical, 10.0)
            .value(Axis::Horizontal, -4.0)
            .relative_direction(Axis::Vertical, AxisRelativeDirection::Inverted),
    );

    let events = desk.events(pointer);
    assert!(events.contains(&(AXIS_SOURCE, vec![1])));
    assert!(events.contains(&(AXIS, vec![9, VERTICAL, fixed(10)])));
    assert!(events.contains(&(AXIS, vec![9, HORIZONTAL, fixed(0).wrapping_sub(1024)])));
    assert!(events.contains(&(AXIS_RELATIVE_DIRECTION, vec![VERTICAL, 1])));
    assert!(events.contains(&(AXIS_RELATIVE_DIRECTION, vec![HORIZONTAL, 0])));
}

#[test]
fn an_axis_without_a_value_is_not_told() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(&mut desk, AxisFrame::new(time()).value(Axis::Vertical, 3.0));

    let events = desk.events(pointer);
    assert_eq!(events.iter().filter(|(opcode, _)| *opcode == AXIS).count(), 1);
}

#[test]
fn the_scale_of_a_client_multiplies_what_is_scrolled() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.compositor_client_state().set_client_scale(2.0);
    desk.client.messages();

    scroll(&mut desk, AxisFrame::new(time()).value(Axis::Vertical, 3.0));

    assert!(
        desk.events(pointer)
            .contains(&(AXIS, vec![9, VERTICAL, fixed(6)]))
    );
}

#[test]
fn stopping_a_scroll_is_told_for_each_axis() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(&mut desk, AxisFrame::new(time()).stop(Axis::Vertical));
    scroll(&mut desk, AxisFrame::new(time()).stop(Axis::Horizontal));

    let events = desk.events(pointer);
    assert!(events.contains(&(AXIS_STOP, vec![9, VERTICAL])));
    assert!(events.contains(&(AXIS_STOP, vec![9, HORIZONTAL])));
}

#[test]
fn a_wheel_is_told_in_steps_of_one_hundred_twenty() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 240)
            .v120(Axis::Horizontal, -120),
    );

    let events = desk.events(pointer);
    assert!(events.contains(&(AXIS_VALUE120, vec![VERTICAL, 240])));
    assert!(events.contains(&(AXIS_VALUE120, vec![HORIZONTAL, (-120i32) as u32])));
}

#[test]
fn a_step_of_zero_is_not_told() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 0)
            .v120(Axis::Horizontal, 0),
    );

    assert!(
        desk.events(pointer)
            .iter()
            .all(|(opcode, _)| *opcode != AXIS_VALUE120)
    );
}

#[test]
fn an_old_client_is_told_whole_steps_when_they_add_up() {
    let (mut desk, _) = Desk::at_version(7);
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 60)
            .v120(Axis::Horizontal, 60),
    );
    assert!(
        desk.events(pointer)
            .iter()
            .all(|(opcode, _)| *opcode != AXIS_DISCRETE)
    );
    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 60)
            .v120(Axis::Horizontal, -180),
    );

    let events = desk.events(pointer);
    assert!(events.contains(&(AXIS_DISCRETE, vec![VERTICAL, 1])));
    assert!(events.contains(&(AXIS_DISCRETE, vec![HORIZONTAL, (-1i32) as u32])));
}

#[test]
fn a_stopped_scroll_forgets_the_steps_that_did_not_add_up() {
    let (mut desk, _) = Desk::at_version(7);
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 100)
            .v120(Axis::Horizontal, 100),
    );
    scroll(
        &mut desk,
        AxisFrame::new(time()).stop(Axis::Vertical).stop(Axis::Horizontal),
    );
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 100)
            .v120(Axis::Horizontal, 100),
    );

    assert!(
        desk.events(pointer)
            .iter()
            .all(|(opcode, _)| *opcode != AXIS_DISCRETE)
    );
}

#[test]
fn leaving_a_surface_forgets_the_steps_that_did_not_add_up() {
    let (mut desk, _) = Desk::at_version(7);
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    scroll(&mut desk, AxisFrame::new(time()).v120(Axis::Vertical, 100));
    desk.client.pointer_leaves();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(&mut desk, AxisFrame::new(time()).v120(Axis::Vertical, 100));

    assert!(
        desk.events(pointer)
            .iter()
            .all(|(opcode, _)| *opcode != AXIS_DISCRETE)
    );
}

#[test]
fn a_wheel_tilt_is_a_wheel_for_a_client_that_does_not_know_it() {
    let (mut desk, _) = Desk::at_version(5);
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .source(AxisSource::WheelTilt)
            .value(Axis::Vertical, 1.0),
    );
    assert!(desk.events(pointer).contains(&(AXIS_SOURCE, vec![WHEEL])));

    let (mut modern, pointer, surface) = pointing();
    modern.client.pointer_moves(surface, 5.0, 6.0);
    modern.client.messages();
    scroll(
        &mut modern,
        AxisFrame::new(time())
            .source(AxisSource::WheelTilt)
            .value(Axis::Vertical, 1.0),
    );
    assert!(modern.events(pointer).contains(&(AXIS_SOURCE, vec![WHEEL_TILT])));
}

#[test]
fn the_scale_of_a_client_multiplies_both_axes() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.compositor_client_state().set_client_scale(2.0);
    desk.client.messages();

    scroll(&mut desk, AxisFrame::new(time()).value(Axis::Horizontal, 3.0));

    assert!(
        desk.events(pointer)
            .contains(&(AXIS, vec![9, HORIZONTAL, fixed(6)]))
    );
}

#[test]
fn the_steps_that_are_left_over_are_added_to_the_next_ones() {
    let (mut desk, _) = Desk::at_version(7);
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 200)
            .v120(Axis::Horizontal, 200),
    );
    let first = desk.events(pointer);
    assert!(first.contains(&(AXIS_DISCRETE, vec![VERTICAL, 1])));
    assert!(first.contains(&(AXIS_DISCRETE, vec![HORIZONTAL, 1])));

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .v120(Axis::Vertical, 40)
            .v120(Axis::Horizontal, 40),
    );
    let second = desk.events(pointer);
    assert!(second.contains(&(AXIS_DISCRETE, vec![VERTICAL, 1])));
    assert!(second.contains(&(AXIS_DISCRETE, vec![HORIZONTAL, 1])));
}

#[test]
fn a_client_of_version_six_knows_the_wheel_tilt() {
    let (mut desk, _) = Desk::at_version(6);
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    scroll(
        &mut desk,
        AxisFrame::new(time())
            .source(AxisSource::WheelTilt)
            .value(Axis::Vertical, 1.0),
    );

    assert!(desk.events(pointer).contains(&(AXIS_SOURCE, vec![WHEEL_TILT])));
}
