// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_cursor_shape_manager_v1` through a fake client

use cursor_icon::CursorIcon;
use wayland_protocols::wp::cursor_shape::v1::server::wp_cursor_shape_device_v1::Shape;

use super::device::shape_to_cursor_icon;
use crate::{
    input::pointer::CursorImageStatus,
    wayland::{fuzz::client::FuzzClient, wire::events_in},
};

const MANAGER_DESTROY: u16 = 0;
const GET_POINTER: u16 = 1;
const DEVICE_DESTROY: u16 = 0;
const SET_SHAPE: u16 = 1;
const SEAT_GET_POINTER: u16 = 0;
const ENTER: u16 = 0;
const INVALID_SHAPE: u32 = 1;
const POINTER: u32 = 4;
const TEXT: u32 = 9;

/// A client whose pointer is over a surface; the serial of the enter event is what lets it set the cursor
struct Shaping {
    client: FuzzClient,
    manager: u32,
    pointer: u32,
    device: u32,
    enter_serial: u32,
}

impl Shaping {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("wp_cursor_shape_manager_v1")[0];
        let seat = client.objects_of("wl_seat")[0];
        let pointer = client.make(seat, SEAT_GET_POINTER, &[], &[]);
        let surface = client.new_surface();
        client.messages();
        let device = client.make(manager, GET_POINTER, &[], &[pointer]);
        client.pointer_moves(surface, 1.0, 1.0);
        let enter = events_in(&client.messages(), pointer)
            .into_iter()
            .find(|(opcode, _)| *opcode == ENTER)
            .expect("an enter event");
        Self {
            client,
            manager,
            pointer,
            device,
            enter_serial: enter.1[0],
        }
    }

    fn shape(&mut self, serial: u32, shape: u32) {
        self.client.send(self.device, SET_SHAPE, &[serial, shape]);
        self.client.messages();
    }
}

#[test]
fn a_shape_with_the_serial_of_the_enter_event_sets_the_cursor() {
    let mut shaping = Shaping::new();
    shaping.shape(shaping.enter_serial, POINTER);
    assert_eq!(
        shaping.client.cursor_images(),
        vec![CursorImageStatus::Named(CursorIcon::Pointer)]
    );
    assert!(shaping.client.protocol_error().is_none());
}

#[test]
fn the_last_shape_wins() {
    let mut shaping = Shaping::new();
    shaping.shape(shaping.enter_serial, POINTER);
    shaping.shape(shaping.enter_serial, TEXT);
    assert_eq!(
        shaping.client.cursor_images().last(),
        Some(&CursorImageStatus::Named(CursorIcon::Text))
    );
}

#[test]
fn a_shape_with_another_serial_is_ignored() {
    let mut shaping = Shaping::new();
    shaping.shape(shaping.enter_serial + 1, POINTER);
    shaping.shape(0, POINTER);
    assert!(shaping.client.cursor_images().is_empty());
    assert!(shaping.client.protocol_error().is_none());
}

#[test]
fn a_shape_the_protocol_does_not_define_is_an_invalid_shape_error() {
    for shape in [0, 37, 1000] {
        let mut shaping = Shaping::new();
        shaping
            .client
            .send(shaping.device, SET_SHAPE, &[shaping.enter_serial, shape]);
        assert_eq!(
            shaping.client.protocol_error(),
            Some((shaping.device, INVALID_SHAPE)),
            "{shape}"
        );
        assert!(shaping.client.cursor_images().is_empty());
    }
}

#[test]
fn a_device_of_a_pointer_that_was_unplugged_does_nothing() {
    let mut shaping = Shaping::new();
    shaping.client.change_capability(0, false);
    shaping.shape(shaping.enter_serial, POINTER);
    assert!(shaping.client.cursor_images().is_empty());
    assert!(shaping.client.protocol_error().is_none());
}

#[test]
fn a_device_made_after_the_pointer_was_unplugged_does_nothing() {
    let mut shaping = Shaping::new();
    shaping.client.change_capability(0, false);
    let device = shaping
        .client
        .make(shaping.manager, GET_POINTER, &[], &[shaping.pointer]);
    shaping
        .client
        .send(device, SET_SHAPE, &[shaping.enter_serial, POINTER]);
    shaping.client.messages();
    assert!(shaping.client.cursor_images().is_empty());
    assert!(shaping.client.protocol_error().is_none());
}

#[test]
fn the_device_outlives_its_manager_and_can_be_destroyed() {
    let mut shaping = Shaping::new();
    shaping.client.send(shaping.manager, MANAGER_DESTROY, &[]);
    shaping.shape(shaping.enter_serial, POINTER);
    assert_eq!(shaping.client.cursor_images().len(), 1);
    shaping.client.send(shaping.device, DEVICE_DESTROY, &[]);
    assert!(shaping.client.protocol_error().is_none());
}

#[test]
fn every_shape_of_the_protocol_has_the_icon_of_its_name() {
    let icons = [
        (Shape::Default, CursorIcon::Default),
        (Shape::ContextMenu, CursorIcon::ContextMenu),
        (Shape::Help, CursorIcon::Help),
        (Shape::Pointer, CursorIcon::Pointer),
        (Shape::Progress, CursorIcon::Progress),
        (Shape::Wait, CursorIcon::Wait),
        (Shape::Cell, CursorIcon::Cell),
        (Shape::Crosshair, CursorIcon::Crosshair),
        (Shape::Text, CursorIcon::Text),
        (Shape::VerticalText, CursorIcon::VerticalText),
        (Shape::Alias, CursorIcon::Alias),
        (Shape::Copy, CursorIcon::Copy),
        (Shape::Move, CursorIcon::Move),
        (Shape::NoDrop, CursorIcon::NoDrop),
        (Shape::NotAllowed, CursorIcon::NotAllowed),
        (Shape::Grab, CursorIcon::Grab),
        (Shape::Grabbing, CursorIcon::Grabbing),
        (Shape::EResize, CursorIcon::EResize),
        (Shape::NResize, CursorIcon::NResize),
        (Shape::NeResize, CursorIcon::NeResize),
        (Shape::NwResize, CursorIcon::NwResize),
        (Shape::SResize, CursorIcon::SResize),
        (Shape::SeResize, CursorIcon::SeResize),
        (Shape::SwResize, CursorIcon::SwResize),
        (Shape::WResize, CursorIcon::WResize),
        (Shape::EwResize, CursorIcon::EwResize),
        (Shape::NsResize, CursorIcon::NsResize),
        (Shape::NeswResize, CursorIcon::NeswResize),
        (Shape::NwseResize, CursorIcon::NwseResize),
        (Shape::ColResize, CursorIcon::ColResize),
        (Shape::RowResize, CursorIcon::RowResize),
        (Shape::AllScroll, CursorIcon::AllScroll),
        (Shape::ZoomIn, CursorIcon::ZoomIn),
        (Shape::ZoomOut, CursorIcon::ZoomOut),
        (Shape::DndAsk, CursorIcon::DndAsk),
        (Shape::AllResize, CursorIcon::AllResize),
    ];
    for (shape, icon) in icons {
        assert_eq!(shape_to_cursor_icon(shape), icon, "{shape:?}");
    }
}

#[test]
fn every_shape_sent_by_a_client_reaches_the_compositor() {
    let mut shaping = Shaping::new();
    for shape in 1..=36 {
        shaping.shape(shaping.enter_serial, shape);
    }
    assert_eq!(shaping.client.cursor_images().len(), 36);
    assert!(shaping.client.protocol_error().is_none());
}
