// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The protocol objects of a tool, the frame a leaving tool owes and what a tool does when it comes twice

use wayland_protocols::wp::tablet::zv2::server::zwp_tablet_tool_v2::ZwpTabletToolV2;

use super::{
    tool_events::{FRAME, MOTION, PROXIMITY_IN, PROXIMITY_OUT, opcodes},
    *,
};
use crate::{input::tablet::tool::TabletToolHandle, wayland::fuzz::FuzzState};

const TOOL_DESTROY: u16 = 1;

#[test]
fn the_handle_of_a_tool_is_found_from_its_object_and_the_objects_of_a_client_from_the_handle() {
    let drawing = Drawing::new();
    let object = drawing.desk.client.resource::<ZwpTabletToolV2>(drawing.tool);
    let client = drawing.desk.client.server_client();

    let from_object = TabletToolHandle::<FuzzState>::from_resource(&object);
    let seat_handle = drawing.desk.client.tablet_seat().get_tool(&pen());
    let objects = seat_handle
        .as_ref()
        .map(|handle| handle.client_tools(&client).count());

    assert!(from_object.is_some());
    assert_eq!(from_object, seat_handle);
    assert_eq!(objects, Some(1));
}

#[test]
fn a_tool_object_that_is_destroyed_leaves_the_others_of_its_client() {
    let mut desk = Desk::new();
    desk.client.add_tool(&pen());
    let (_, first_tools) = desk.announced(desk.seat);
    let second_seat = desk.another_seat();
    let (_, second_tools) = desk.announced(second_seat);
    let client = desk.client.server_client();
    let handle = desk.client.tablet_seat().get_tool(&pen()).unwrap();
    assert_eq!(handle.client_tools(&client).count(), 2);

    desk.client.send(first_tools[0], TOOL_DESTROY, &[]);

    assert_eq!(handle.client_tools(&client).count(), 1);
    let remaining = desk.client.resource::<ZwpTabletToolV2>(second_tools[0]);
    assert!(handle.client_tools(&client).any(|object| object == remaining));
}

#[test]
fn a_tool_that_left_pays_its_frame_once_even_after_a_frame_before_it() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_frame(&pen());
    drawing.desk.client.tool_leaves(&pen(), 6);
    drawing.tool_events();

    drawing.desk.client.tool_frame(&pen());
    assert_eq!(opcodes(&drawing.tool_events()), [FRAME]);

    drawing.desk.client.tool_frame(&pen());
    assert_eq!(drawing.tool_events(), vec![], "a frame is owed once");
}

#[test]
fn a_tool_that_comes_again_while_the_tip_grab_is_held_is_taken_out_and_brought_in() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.tool_events();

    drawing
        .desk
        .client
        .tool_enters(&pen(), &tablet(), Some(drawing.over), 7);

    let events = drawing.tool_events();
    let codes = opcodes(&events);
    assert!(codes.contains(&PROXIMITY_OUT), "{events:?}");
    assert!(codes.contains(&PROXIMITY_IN), "{events:?}");
    assert!(codes.contains(&MOTION), "{events:?}");
}
