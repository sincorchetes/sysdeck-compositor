// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a client is told as a tool comes, moves, touches and goes

use super::*;
use crate::input::tablet::tool::AxisFrame;

pub(super) const PROXIMITY_IN: u16 = 6;
pub(super) const PROXIMITY_OUT: u16 = 7;
pub(super) const DOWN: u16 = 8;
pub(super) const UP: u16 = 9;
pub(super) const MOTION: u16 = 10;
pub(super) const PRESSURE: u16 = 11;
pub(super) const DISTANCE: u16 = 12;
pub(super) const TILT: u16 = 13;
pub(super) const ROTATION: u16 = 14;
pub(super) const SLIDER: u16 = 15;
pub(super) const WHEEL: u16 = 16;
pub(super) const BUTTON: u16 = 17;
pub(super) const FRAME: u16 = 18;
pub(super) const STYLUS: u32 = 0x14b;

pub(super) fn opcodes(events: &[(u16, Vec<u32>)]) -> Vec<u16> {
    events.iter().map(|(opcode, _)| *opcode).collect()
}

#[test]
fn a_tool_that_comes_over_a_surface_is_told_where_with_the_place_of_the_surface_as_origin() {
    let mut drawing = Drawing::new();
    drawing
        .desk
        .client
        .tool_enters(&pen(), &tablet(), Some(drawing.over), 5);
    assert_eq!(
        drawing.tool_events(),
        vec![
            (PROXIMITY_IN, vec![5, drawing.tablet, drawing.surface]),
            (MOTION, vec![fixed(5.0), fixed(5.0)]),
        ]
    );
    assert_eq!(drawing.desk.client.tool_location(&pen()), Some((15.0, 25.0)));
}

#[test]
fn a_tool_that_comes_over_nothing_tells_the_client_nothing() {
    let mut drawing = Drawing::new();
    drawing.desk.client.tool_enters(&pen(), &tablet(), None, 5);
    assert!(drawing.tool_events().is_empty());
    assert_eq!(drawing.desk.client.tool_location(&pen()), Some((0.0, 0.0)));
}

#[test]
fn the_events_of_a_tool_that_is_not_in_proximity_are_ignored() {
    let mut drawing = Drawing::new();
    drawing.desk.client.tool_moves(&pen(), Some(drawing.over), 5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.tool_up(&pen(), 7);
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 8);
    drawing
        .desk
        .client
        .tool_axes(&pen(), AxisFrame::new().pressure(0.5));
    drawing.desk.client.tool_frame(&pen());
    drawing.desk.client.tool_leaves(&pen(), 9);
    assert!(drawing.tool_events().is_empty());
    assert_eq!(drawing.desk.client.tool_location(&pen()), None);
}

#[test]
fn a_tool_that_moves_over_the_surface_is_told_the_place_inside_it() {
    let mut drawing = Drawing::entered(5);
    let over = Over {
        location: (16.5, 30.0),
        ..drawing.over
    };
    drawing.desk.client.tool_moves(&pen(), Some(over), 6);
    assert_eq!(
        drawing.tool_events(),
        vec![(MOTION, vec![fixed(6.5), fixed(10.0)])]
    );
}

#[test]
fn a_tool_that_leaves_the_surface_for_nothing_or_for_another_is_told_so() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_moves(&pen(), None, 6);
    assert_eq!(drawing.tool_events(), vec![(PROXIMITY_OUT, vec![])]);

    let other = drawing.desk.client.new_surface();
    let over = Over {
        surface: other,
        origin: (100.0, 200.0),
        location: (150.0, 250.0),
    };
    drawing.desk.client.tool_moves(&pen(), Some(over), 7);
    let events = drawing.tool_events();
    // the frame that ends the proximity out of before comes first, so that the proximity in is another packet
    assert_eq!(opcodes(&events), [FRAME, PROXIMITY_IN, MOTION]);
    assert_eq!(events[1].1, vec![7, drawing.tablet, other]);
    assert_eq!(events[2].1, vec![fixed(50.0), fixed(50.0)]);

    drawing.desk.client.tool_moves(&pen(), Some(drawing.over), 8);
    assert_eq!(
        opcodes(&drawing.tool_events()),
        [PROXIMITY_OUT, FRAME, PROXIMITY_IN, MOTION]
    );
}

#[test]
fn a_tool_that_comes_again_without_leaving_is_taken_out_first() {
    let mut drawing = Drawing::entered(5);
    drawing
        .desk
        .client
        .tool_enters(&pen(), &tablet(), Some(drawing.over), 6);
    let events = drawing.tool_events();
    assert_eq!(opcodes(&events), [PROXIMITY_OUT, PROXIMITY_IN, MOTION]);
    assert_eq!(events[1].1[0], 6);
}

#[test]
fn a_frame_ends_the_events_and_only_when_there_are_some() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_frame(&pen());
    assert_eq!(drawing.tool_events(), vec![(FRAME, vec![9])]);
    drawing.desk.client.tool_frame(&pen());
    assert!(drawing.tool_events().is_empty());
}

#[test]
fn the_tip_and_the_buttons_are_told_with_their_serials() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 7);
    drawing.desk.client.tool_button(&pen(), STYLUS, false, 8);
    assert_eq!(
        drawing.tool_events(),
        vec![
            (DOWN, vec![6]),
            (BUTTON, vec![7, STYLUS, 1]),
            (BUTTON, vec![8, STYLUS, 0]),
        ]
    );
}

#[test]
fn the_axes_are_told_in_the_units_of_the_protocol() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_axes(
        &pen(),
        AxisFrame::new()
            .pressure(0.5)
            .distance(1.0)
            .tilt(15.0, -25.0)
            .rotation(90.0)
            .slider(0.5)
            .wheel(45.0, 3),
    );
    assert_eq!(
        drawing.tool_events(),
        vec![
            (PRESSURE, vec![32767]),
            (DISTANCE, vec![65535]),
            (TILT, vec![fixed(15.0), fixed(-25.0)]),
            (ROTATION, vec![fixed(90.0)]),
            (SLIDER, vec![32767]),
            (WHEEL, vec![fixed(45.0), 3]),
        ]
    );
}

#[test]
fn an_axis_frame_with_only_some_axes_tells_only_those() {
    let mut drawing = Drawing::entered(5);
    drawing
        .desk
        .client
        .tool_axes(&pen(), AxisFrame::new().rotation(10.0));
    assert_eq!(drawing.tool_events(), vec![(ROTATION, vec![fixed(10.0)])]);
    drawing.desk.client.tool_axes(&pen(), AxisFrame::new());
    assert!(drawing.tool_events().is_empty());
}

#[test]
fn the_tip_that_goes_up_has_no_pressure_left() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.messages();
    drawing.desk.client.tool_up(&pen(), 7);
    // and the surface the tool is over is told where it is, as the grab of the tip is over
    assert_eq!(
        drawing.tool_events(),
        vec![
            (PRESSURE, vec![0]),
            (UP, vec![]),
            (MOTION, vec![fixed(5.0), fixed(5.0)])
        ]
    );
}

#[test]
fn a_tool_that_is_down_keeps_its_surface_until_it_goes_up() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.messages();

    let other = drawing.desk.client.new_surface();
    let over = Over {
        surface: other,
        origin: (100.0, 200.0),
        location: (150.0, 250.0),
    };
    drawing.desk.client.tool_moves(&pen(), Some(over), 7);
    assert_eq!(
        drawing.tool_events(),
        vec![(MOTION, vec![fixed(140.0), fixed(230.0)])]
    );
}

#[test]
fn a_tool_that_leaves_lets_go_of_what_it_held() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 7);
    drawing.desk.client.messages();
    drawing.desk.client.tool_leaves(&pen(), 8);
    let events = drawing.tool_events();
    let codes = opcodes(&events);
    assert_eq!(codes.last(), Some(&PROXIMITY_OUT));
    let released = events
        .iter()
        .position(|event| *event == (BUTTON, vec![8, STYLUS, 0]))
        .expect("the button released");
    let up = codes.iter().position(|code| *code == UP).expect("the tip up");
    assert!(released < codes.len() - 1);
    assert!(up < codes.len() - 1);
    assert_eq!(drawing.desk.client.tool_location(&pen()), None);
}

#[test]
fn a_tool_that_leaves_without_a_button_or_a_tip_down_only_leaves() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_leaves(&pen(), 6);
    assert_eq!(drawing.tool_events(), vec![(PROXIMITY_OUT, vec![])]);
}

#[test]
fn a_second_instance_of_the_tool_is_told_as_well() {
    let mut drawing = Drawing::entered(5);
    let second = drawing.desk.another_seat();
    let messages = drawing.desk.client.messages();
    let tool = events_in(&messages, second)
        .into_iter()
        .find(|(opcode, _)| *opcode == TOOL_ADDED)
        .expect("the tool")
        .1[0];
    drawing.desk.client.tool_moves(
        &pen(),
        Some(Over {
            location: (20.0, 30.0),
            ..drawing.over
        }),
        6,
    );
    let messages = drawing.desk.client.messages();
    let expected = vec![(MOTION, vec![fixed(10.0), fixed(10.0)])];
    assert_eq!(events_in(&messages, drawing.tool), expected);
    assert_eq!(events_in(&messages, tool), expected);
}
