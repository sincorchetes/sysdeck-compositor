// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The cursor of a tool: `set_cursor` and the cursor shape

use cursor_icon::CursorIcon;

use super::*;
use crate::{
    input::pointer::{CursorImageAttributes, CursorImageStatus},
    wayland::compositor::{get_role, give_role, with_states},
};

const SET_CURSOR: u16 = 0;
const TOOL_DESTROY: u16 = 1;
const ROLE: u32 = 0;
const GET_TABLET_TOOL_V2: u16 = 2;
const SET_SHAPE: u16 = 1;
const POINTER_SHAPE: u32 = 4;

#[test]
fn a_cursor_set_with_the_serial_of_the_proximity_is_shown_with_its_hotspot() {
    let mut drawing = Drawing::entered(5);
    let cursor = drawing.desk.client.new_surface();
    drawing
        .desk
        .client
        .send(drawing.tool, SET_CURSOR, &[5, cursor, 3, 4]);
    let surface = drawing.desk.client.server_surface(cursor);

    assert_eq!(
        drawing.desk.client.tablet_cursor_images(),
        vec![CursorImageStatus::Surface(surface.clone())]
    );
    let hotspot = with_states(&surface, |states| {
        states
            .data_map
            .get::<std::sync::Mutex<CursorImageAttributes>>()
            .unwrap()
            .lock()
            .unwrap()
            .hotspot
    });
    assert_eq!((hotspot.x, hotspot.y), (3, 4));
    assert_eq!(get_role(&surface), Some("cursor_image"));
    assert!(drawing.desk.client.protocol_error().is_none());
}

#[test]
fn a_cursor_with_no_surface_hides_it() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.send(drawing.tool, SET_CURSOR, &[5, 0, 0, 0]);
    drawing.desk.client.messages();
    assert_eq!(
        drawing.desk.client.tablet_cursor_images(),
        vec![CursorImageStatus::Hidden]
    );
}

#[test]
fn a_cursor_with_another_serial_is_ignored() {
    let mut drawing = Drawing::entered(5);
    let cursor = drawing.desk.client.new_surface();
    drawing
        .desk
        .client
        .send(drawing.tool, SET_CURSOR, &[6, cursor, 0, 0]);
    drawing.desk.client.send(drawing.tool, SET_CURSOR, &[0, 0, 0, 0]);
    drawing.desk.client.messages();
    assert!(drawing.desk.client.tablet_cursor_images().is_empty());
    assert!(drawing.desk.client.protocol_error().is_none());
}

#[test]
fn a_cursor_surface_with_another_role_is_an_error_of_the_tool() {
    let mut drawing = Drawing::entered(5);
    let cursor = drawing.desk.client.new_surface();
    let surface = drawing.desk.client.server_surface(cursor);
    give_role(&surface, "other_role").unwrap();
    drawing
        .desk
        .client
        .send(drawing.tool, SET_CURSOR, &[5, cursor, 0, 0]);
    assert_eq!(drawing.desk.client.protocol_error(), Some((drawing.tool, ROLE)));
    assert!(drawing.desk.client.tablet_cursor_images().is_empty());
}

#[test]
fn the_same_surface_can_be_the_cursor_again() {
    let mut drawing = Drawing::entered(5);
    let cursor = drawing.desk.client.new_surface();
    for _ in 0..2 {
        drawing
            .desk
            .client
            .send(drawing.tool, SET_CURSOR, &[5, cursor, 0, 0]);
    }
    drawing.desk.client.messages();
    assert_eq!(drawing.desk.client.tablet_cursor_images().len(), 2);
    assert!(drawing.desk.client.protocol_error().is_none());
}

#[test]
fn a_tool_that_was_taken_away_cannot_set_the_cursor() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.remove_tool(&pen());
    drawing.desk.client.messages();
    drawing.desk.client.send(drawing.tool, SET_CURSOR, &[5, 0, 0, 0]);
    drawing.desk.client.messages();
    assert!(drawing.desk.client.tablet_cursor_images().is_empty());
    assert!(drawing.desk.client.protocol_error().is_none());
}

#[test]
fn a_tool_can_be_destroyed() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.send(drawing.tool, TOOL_DESTROY, &[]);
    drawing.desk.client.tool_moves(&pen(), None, 6);
    assert!(drawing.desk.client.protocol_error().is_none());
    assert!(drawing.tool_events().is_empty());
}

#[test]
fn a_shape_with_the_serial_of_the_proximity_sets_the_cursor_of_the_tool() {
    let mut drawing = Drawing::entered(5);
    let manager = drawing.desk.client.objects_of("wp_cursor_shape_manager_v1")[0];
    let device = drawing
        .desk
        .client
        .make(manager, GET_TABLET_TOOL_V2, &[], &[drawing.tool]);
    drawing.desk.client.send(device, SET_SHAPE, &[6, POINTER_SHAPE]);
    drawing.desk.client.messages();
    assert!(drawing.desk.client.tablet_cursor_images().is_empty());

    drawing.desk.client.send(device, SET_SHAPE, &[5, POINTER_SHAPE]);
    drawing.desk.client.messages();
    assert_eq!(
        drawing.desk.client.tablet_cursor_images(),
        vec![CursorImageStatus::Named(CursorIcon::Pointer)]
    );
    assert!(drawing.desk.client.protocol_error().is_none());
}
