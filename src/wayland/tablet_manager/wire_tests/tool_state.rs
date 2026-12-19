// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a tool remembers between its events: the tip, the buttons, the focus it left and the frame it owes

use super::{
    tool_events::{BUTTON, FRAME, MOTION, PRESSURE, PROXIMITY_IN, PROXIMITY_OUT, STYLUS, UP, opcodes},
    *,
};

const SECOND_BUTTON: u32 = STYLUS + 1;

fn count(events: &[(u16, Vec<u32>)], wanted: u16) -> usize {
    events.iter().filter(|(opcode, _)| *opcode == wanted).count()
}

#[test]
fn a_tool_that_leaves_with_its_tip_down_and_a_button_held_releases_both_first() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 7);
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    drawing.desk.client.tool_leaves(&pen(), 8);

    let events = drawing.tool_events();
    assert_eq!(
        opcodes(&events),
        [BUTTON, PRESSURE, UP, PROXIMITY_OUT],
        "{events:?}"
    );
    assert_eq!(events[0].1[1..], [STYLUS, 0], "the button is released");
    assert_eq!(
        events[1].1,
        [0],
        "the pressure goes to zero before the tip goes up"
    );
}

#[test]
fn a_tool_that_leaves_releases_only_the_buttons_still_held() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 6);
    drawing.desk.client.tool_button(&pen(), SECOND_BUTTON, true, 7);
    drawing.desk.client.tool_button(&pen(), STYLUS, false, 8);
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    drawing.desk.client.tool_leaves(&pen(), 9);

    let events = drawing.tool_events();
    assert_eq!(opcodes(&events), [BUTTON, PROXIMITY_OUT], "{events:?}");
    assert_eq!(events[0].1[1..], [SECOND_BUTTON, 0]);
}

#[test]
fn a_tool_that_left_is_not_in_proximity_and_its_events_are_ignored() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_leaves(&pen(), 6);
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    drawing.desk.client.tool_moves(&pen(), Some(drawing.over), 7);
    drawing.desk.client.tool_down(&pen(), 8);

    assert_eq!(drawing.tool_events(), vec![]);
}

#[test]
fn the_frame_a_tool_owes_when_it_left_is_sent_even_though_it_is_not_in_proximity() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_leaves(&pen(), 6);
    drawing.tool_events();

    drawing.desk.client.tool_frame(&pen());

    assert_eq!(opcodes(&drawing.tool_events()), [FRAME]);
}

#[test]
fn a_tool_that_leaves_one_surface_and_comes_over_another_pays_the_frame_it_owed_to_the_first() {
    let mut drawing = Drawing::entered(5);
    let second = drawing.desk.client.new_surface();
    let over_second = Over {
        surface: second,
        ..drawing.over
    };
    drawing.desk.client.tool_leaves(&pen(), 6);
    drawing
        .desk
        .client
        .tool_enters(&pen(), &tablet(), Some(over_second), 7);
    drawing.tool_events();

    drawing.desk.client.tool_leaves(&pen(), 8);

    let events = drawing.tool_events();
    assert_eq!(opcodes(&events), [PROXIMITY_OUT, FRAME], "{events:?}");
}

#[test]
fn a_tool_that_leaves_and_comes_back_over_the_same_surface_is_told_one_frame() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_leaves(&pen(), 6);
    drawing
        .desk
        .client
        .tool_enters(&pen(), &tablet(), Some(drawing.over), 7);
    drawing.tool_events();

    drawing.desk.client.tool_frame(&pen());

    assert_eq!(count(&drawing.tool_events(), FRAME), 1);
}

#[test]
fn a_tool_that_moves_to_another_surface_leaves_the_first_with_its_frame_and_enters_the_second() {
    let mut drawing = Drawing::entered(5);
    let second = drawing.desk.client.new_surface();
    let over_second = Over {
        surface: second,
        origin: (0.0, 0.0),
        location: (3.0, 4.0),
    };
    drawing.tool_events();

    drawing.desk.client.tool_moves(&pen(), Some(over_second), 6);

    let events = drawing.tool_events();
    assert_eq!(
        opcodes(&events),
        [PROXIMITY_OUT, FRAME, PROXIMITY_IN, MOTION],
        "{events:?}"
    );
}

#[test]
fn a_tip_that_goes_up_after_a_down_is_told_with_its_pressure_at_zero() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.tool_events();

    drawing.desk.client.tool_up(&pen(), 7);

    // the grab the tip started ends and gives the place back with a motion
    assert_eq!(opcodes(&drawing.tool_events()), [PRESSURE, UP, MOTION]);
}

#[test]
fn a_tool_that_comes_back_starts_with_its_tip_up_and_no_button_held() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.tool_leaves(&pen(), 7);
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    drawing
        .desk
        .client
        .tool_enters(&pen(), &tablet(), Some(drawing.over), 8);

    assert_eq!(opcodes(&drawing.tool_events()), [PROXIMITY_IN, MOTION]);
}
