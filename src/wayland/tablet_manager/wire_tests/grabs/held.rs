// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The grab of a tool as the compositor holds it: its serial, its start data and how it ends

use super::*;

#[test]
fn a_tool_without_a_grab_says_so() {
    let mut drawing = Drawing::entered(5);

    let (is, has, start, with) = drawing.desk.client.with_tool(&pen(), |tool, _| {
        (
            tool.is_grabbed(),
            tool.has_grab(Serial::from(1)),
            tool.grab_start_data().is_none(),
            tool.with_grab(|_, _| ()).is_none(),
        )
    });

    assert!(!is && !has && start && with);
}

#[test]
fn a_grab_is_known_by_its_serial_and_its_start_data() {
    let mut drawing = Drawing::entered(5);
    let log = log();

    grab(&mut drawing, TestGrab::new(&log), 7, Focus::Keep);

    assert!(grabbed(&mut drawing));
    let (has, other, trigger, serial) = drawing.desk.client.with_tool(&pen(), |tool, _| {
        (
            tool.has_grab(Serial::from(7)),
            tool.has_grab(Serial::from(8)),
            tool.grab_start_data()
                .map(|start| matches!(start.trigger, GrabTrigger::Proximity)),
            tool.with_grab(|serial, _| serial),
        )
    });
    assert!(has);
    assert!(!other);
    assert_eq!(trigger, Some(true));
    assert_eq!(serial, Some(Serial::from(7)));
}

#[test]
fn a_grab_that_keeps_the_focus_tells_the_client_nothing_and_one_that_clears_it_makes_the_tool_leave() {
    let mut drawing = Drawing::entered(5);
    let log = log();

    grab(&mut drawing, TestGrab::new(&log), 6, Focus::Keep);
    assert_eq!(drawing.tool_events(), vec![]);

    grab(&mut drawing, TestGrab::new(&log), 7, Focus::Clear);
    assert!(opcodes(&drawing.tool_events()).contains(&PROXIMITY_OUT));
}

#[test]
fn ending_a_grab_tells_it_gives_the_focus_back_and_a_new_grab_ends_the_old_one() {
    let mut drawing = Drawing::entered(5);
    let (first, second) = (log(), log());
    grab(&mut drawing, TestGrab::new(&first), 1, Focus::Clear);
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    grab(&mut drawing, TestGrab::new(&second), 2, Focus::Keep);
    assert_eq!(entries(&first), ["grab: unset"]);

    drawing.desk.client.with_tool(&pen(), |tool, data| {
        tool.unset_grab(data, Serial::from(3), InputTime::from_millis(1));
        tool.unset_grab(data, Serial::from(4), InputTime::from_millis(1));
    });

    assert!(!grabbed(&mut drawing));
    assert_eq!(entries(&second), ["grab: unset"]);
    assert!(
        opcodes(&drawing.tool_events()).contains(&PROXIMITY_IN),
        "the focus came back"
    );
}

#[test]
fn a_grab_set_while_the_tool_is_out_of_proximity_is_refused() {
    let mut drawing = Drawing::entered(5);
    let (first, second) = (log(), log());
    grab(&mut drawing, TestGrab::new(&first), 1, Focus::Keep);
    drawing.desk.client.tool_leaves(&pen(), 2);

    grab(&mut drawing, TestGrab::new(&second), 3, Focus::Keep);

    assert!(!grabbed(&mut drawing));
    assert_eq!(
        entries(&first),
        ["grab: unset"],
        "the old one was ended all the same"
    );
}
