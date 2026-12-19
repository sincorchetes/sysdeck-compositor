// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a grab of the compositor sees of the tool and how it hands it over

use super::*;

#[test]
fn a_grab_sees_the_focus_the_location_the_buttons_and_the_tablet() {
    let mut drawing = Drawing::entered(5);
    let log = log();
    grab(&mut drawing, TestGrab::new(&log), 1, Focus::Keep);
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 2);
    drawing.desk.client.tool_button(&pen(), STYLUS + 1, true, 3);
    log.lock().unwrap().clear();

    drawing.desk.client.tool_button(&pen(), STYLUS, false, 4);

    assert_eq!(
        entries(&log),
        [
            "grab: button",
            "grab: focus=true",
            "grab: location=(15, 25)",
            &format!("grab: pressed=[{}]", STYLUS + 1),
            "grab: tablet=Tablet",
            "grab: handle=true"
        ]
    );
}

#[test]
fn a_grab_can_end_itself_and_give_the_focus_back() {
    let mut drawing = Drawing::entered(5);
    let log = log();
    let mut ending = TestGrab::new(&log);
    ending.on_button = OnButton::EndAndRestoreFocus;
    grab(&mut drawing, ending, 1, Focus::Clear);
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    drawing.desk.client.tool_button(&pen(), STYLUS, true, 2);

    assert!(!grabbed(&mut drawing));
    assert!(opcodes(&drawing.tool_events()).contains(&PROXIMITY_IN));
}

#[test]
fn a_grab_can_hand_the_tool_over_to_another() {
    let mut drawing = Drawing::entered(5);
    let (first, second) = (log(), log());
    let mut handing = TestGrab::new(&first);
    handing.on_button = OnButton::HandOverToAnother;
    handing.next = Some(second.clone());
    grab(&mut drawing, handing, 1, Focus::Keep);

    drawing.desk.client.tool_button(&pen(), STYLUS, true, 2);
    drawing.desk.client.tool_button(&pen(), STYLUS, false, 3);

    assert!(entries(&first).contains(&"grab: unset".to_owned()));
    assert!(entries(&second).contains(&"next: button".to_owned()));
}

#[test]
fn a_grab_of_a_surface_that_is_gone_ends_with_the_next_event() {
    let mut drawing = Drawing::entered(5);
    let log = log();
    let surface = drawing.desk.client.resource::<WlSurface>(drawing.surface);
    grab(&mut drawing, TestGrab::on(&log, Some(surface)), 1, Focus::Keep);
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 2);
    assert!(grabbed(&mut drawing), "its surface is alive");
    log.lock().unwrap().clear();

    drawing.desk.client.send(drawing.surface, 0, &[]);
    drawing.desk.client.tool_button(&pen(), STYLUS, false, 3);

    assert!(!grabbed(&mut drawing));
    assert_eq!(entries(&log), ["grab: unset"]);
}
