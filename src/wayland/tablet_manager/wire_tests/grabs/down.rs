// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The grab a tip starts, and the default grab that is left without it

use super::*;

#[test]
fn the_tip_starts_a_grab_that_passes_every_event_on_until_it_goes_up() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    assert!(grabbed(&mut drawing));
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    drawing
        .desk
        .client
        .tool_axes(&pen(), AxisFrame::new().pressure(0.5));
    drawing.desk.client.tool_button(&pen(), STYLUS, true, 7);
    drawing.desk.client.tool_down(&pen(), 8);
    drawing.desk.client.tool_frame(&pen());

    let events = drawing.tool_events();
    assert_eq!(opcodes(&events), [PRESSURE, BUTTON, DOWN, FRAME], "{events:?}");

    drawing.desk.client.tool_up(&pen(), 9);
    assert!(!grabbed(&mut drawing));
}

#[test]
fn the_grab_of_the_tip_can_be_printed_and_holds_the_focus_it_started_with() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);

    let (grab, start, location) = drawing.desk.client.with_tool(&pen(), |tool, _| {
        (
            tool.with_grab(|_, grab| format!("{:?}", grab.downcast_ref::<DownGrab<FuzzState>>().unwrap())),
            tool.grab_start_data().map(|start| format!("{start:?}")),
            tool.grab_start_data()
                .map(|start| (start.location.x, start.location.y)),
        )
    });

    let grab = grab.unwrap();
    assert!(grab.starts_with("DownGrab"), "{grab}");
    assert!(grab.contains("start_data"), "{grab}");
    let start = start.unwrap();
    assert!(start.starts_with("GrabStartData"), "{start}");
    assert!(start.contains("Tip"), "{start}");
    assert_eq!(location, Some((15.0, 25.0)));
}

#[test]
fn without_a_grab_a_tip_that_goes_up_and_a_button_are_told() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.with_tool(&pen(), |tool, data| {
        tool.unset_grab(data, Serial::from(7), InputTime::from_millis(1));
    });
    drawing.desk.client.tool_frame(&pen());
    drawing.tool_events();

    drawing.desk.client.tool_up(&pen(), 8);
    assert_eq!(opcodes(&drawing.tool_events()), [PRESSURE, UP]);

    drawing.desk.client.tool_button(&pen(), STYLUS, true, 9);
    assert_eq!(opcodes(&drawing.tool_events()), [BUTTON]);
}
