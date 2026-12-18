// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_pointer`: what the client is told as the pointer moves, and when it may set the cursor

use super::*;
use crate::{
    backend::input::{Axis, AxisRelativeDirection, AxisSource, InputTime},
    input::pointer::{AxisFrame, CursorImageStatus},
};

pub(super) const SET_CURSOR: u16 = 0;
pub(super) const ENTER: u16 = 0;
pub(super) const LEAVE: u16 = 1;
pub(super) const MOTION: u16 = 2;
pub(super) const BUTTON: u16 = 3;
pub(super) const AXIS: u16 = 4;
pub(super) const FRAME: u16 = 5;
pub(super) const AXIS_SOURCE: u16 = 6;
pub(super) const AXIS_STOP: u16 = 7;
pub(super) const AXIS_DISCRETE: u16 = 8;
pub(super) const AXIS_VALUE120: u16 = 9;
pub(super) const AXIS_RELATIVE_DIRECTION: u16 = 10;
pub(super) const VERTICAL: u32 = 0;
pub(super) const HORIZONTAL: u32 = 1;
pub(super) const ROLE: u32 = 0;
pub(super) const WHEEL: u32 = 0;
pub(super) const WHEEL_TILT: u32 = 3;
pub(super) const LEFT_BUTTON: u32 = 0x110;

/// A client with a pointer over a surface; what the pointer was told is read
pub(super) fn pointing() -> (Desk, u32, u32) {
    let mut desk = Desk::new();
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    (desk, pointer, surface)
}

pub(super) fn scroll(desk: &mut Desk, frame: AxisFrame) {
    desk.client.pointer_scrolls(frame);
}

pub(super) fn time() -> InputTime {
    InputTime::from_millis(9)
}

#[test]
fn the_pointer_enters_a_surface_and_moves_over_it() {
    let (mut desk, pointer, surface) = pointing();

    desk.client.pointer_moves(surface, 5.0, 6.0);

    assert_eq!(
        desk.events(pointer),
        vec![(ENTER, vec![1, surface, fixed(5), fixed(6)]), (FRAME, vec![]),]
    );
    desk.client.pointer_moves(surface, 7.0, 8.0);
    assert_eq!(
        desk.events(pointer),
        vec![(MOTION, vec![1, fixed(7), fixed(8)]), (FRAME, vec![])]
    );
}

#[test]
fn the_position_of_a_client_with_a_scale_is_multiplied_by_it() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.compositor_client_state().set_client_scale(2.0);

    desk.client.pointer_moves(surface, 5.0, 6.0);

    let events = desk.events(pointer);
    assert_eq!(events[0], (ENTER, vec![1, surface, fixed(10), fixed(12)]));
}

#[test]
fn a_pointer_made_while_the_pointer_is_over_a_surface_is_told_at_once() {
    let mut desk = Desk::new();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);

    let pointer = desk.pointer();

    assert_eq!(
        desk.events(pointer),
        vec![(ENTER, vec![1, surface, fixed(5), fixed(6)]), (FRAME, vec![])]
    );
}

#[test]
fn a_pointer_of_version_four_has_no_frames() {
    let (mut desk, _) = Desk::at_version(4);
    let pointer = desk.pointer();
    let surface = desk.surface();
    desk.client.messages();
    desk.client.pointer_moves(surface, 5.0, 6.0);

    let events = desk.events(pointer);

    assert_eq!(events.len(), 1);
    assert!(events.iter().all(|(opcode, _)| *opcode != FRAME));
}

#[test]
fn leaving_tells_the_pointer_and_ends_the_frame() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    desk.client.pointer_leaves();

    assert_eq!(
        desk.events(pointer),
        vec![(LEAVE, vec![2, surface]), (FRAME, vec![])]
    );
}

#[test]
fn a_button_is_told_with_its_serial_time_and_state() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    desk.client.pointer_button(true, 30);
    desk.client.pointer_button(false, 31);

    assert_eq!(
        desk.events(pointer),
        vec![
            (BUTTON, vec![30, 1, LEFT_BUTTON, 1]),
            (FRAME, vec![]),
            (BUTTON, vec![31, 1, LEFT_BUTTON, 0]),
            (FRAME, vec![]),
        ]
    );
}

/// The client sets the cursor with the serial of the last enter
fn set_cursor(desk: &mut Desk, pointer: u32, serial: u32, surface: u32, hotspot: (i32, i32)) {
    desk.client.send(
        pointer,
        SET_CURSOR,
        &[serial, surface, hotspot.0 as u32, hotspot.1 as u32],
    );
    desk.client.messages();
}

#[test]
fn the_client_with_the_pointer_sets_the_cursor_with_the_serial_of_the_enter() {
    let (mut desk, pointer, surface) = pointing();
    let cursor = desk.surface();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    set_cursor(&mut desk, pointer, 1, cursor, (3, 4));

    let images = desk.client.cursor_images();
    assert_eq!(images.len(), 1);
    assert!(matches!(&images[0], CursorImageStatus::Surface(_)));
}

#[test]
fn a_cursor_with_a_serial_that_is_not_the_one_of_the_enter_is_ignored() {
    let (mut desk, pointer, surface) = pointing();
    let cursor = desk.surface();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    set_cursor(&mut desk, pointer, 99, cursor, (0, 0));

    assert!(desk.client.cursor_images().is_empty());
}

#[test]
fn a_cursor_without_the_pointer_over_the_client_is_ignored() {
    let (mut desk, pointer, surface) = pointing();
    let cursor = desk.surface();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.pointer_leaves();
    desk.client.messages();

    let before = desk.client.cursor_images().len();

    set_cursor(&mut desk, pointer, 1, cursor, (0, 0));

    assert_eq!(desk.client.cursor_images().len(), before);
}

#[test]
fn no_surface_hides_the_cursor() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    set_cursor(&mut desk, pointer, 1, 0, (0, 0));

    assert!(matches!(
        desk.client.cursor_images().as_slice(),
        [CursorImageStatus::Hidden]
    ));
}

#[test]
fn the_same_surface_can_be_the_cursor_again() {
    let (mut desk, pointer, surface) = pointing();
    let cursor = desk.surface();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    set_cursor(&mut desk, pointer, 1, cursor, (0, 0));
    set_cursor(&mut desk, pointer, 1, cursor, (1, 1));

    assert_eq!(desk.client.protocol_error(), None);
    assert_eq!(desk.client.cursor_images().len(), 2);
}

#[test]
fn a_surface_with_another_role_cannot_be_the_cursor() {
    let (mut desk, pointer, surface) = pointing();
    let other = desk.surface();
    let server = desk
        .client
        .resource::<wayland_server::protocol::wl_surface::WlSurface>(other);
    crate::wayland::compositor::give_role(&server, "another").unwrap();
    desk.client.pointer_moves(surface, 5.0, 6.0);
    desk.client.messages();

    let before = desk.client.cursor_images().len();

    desk.client.send(pointer, SET_CURSOR, &[1, other, 0, 0]);

    assert_eq!(desk.client.protocol_error(), Some((pointer, ROLE)));
    assert_eq!(desk.client.cursor_images().len(), before);
}

#[test]
fn a_released_pointer_is_told_nothing_more() {
    let (mut desk, pointer, surface) = pointing();
    desk.client.send(pointer, RELEASE, &[]);
    desk.client.messages();

    desk.client.pointer_moves(surface, 5.0, 6.0);

    assert_eq!(desk.events(pointer), vec![]);
    assert_eq!(desk.client.pointers_of_client(pointer), (false, 0));
}

#[test]
fn the_pointer_api_finds_the_pointers_of_a_client() {
    let (mut desk, pointer, _) = pointing();
    desk.client.messages();

    assert_eq!(desk.client.pointers_of_client(pointer), (true, 1));
}

#[test]
fn a_pointer_made_over_a_surface_not_at_the_origin_is_told_the_place_inside_the_surface() {
    let mut desk = Desk::new();
    let surface = desk.surface();
    desk.client.messages();
    desk.client
        .pointer_moves_over(surface, (10.0, 20.0), (15.0, 26.0));

    let pointer = desk.pointer();

    assert_eq!(
        desk.events(pointer),
        vec![(ENTER, vec![1, surface, fixed(5), fixed(6)]), (FRAME, vec![])]
    );
}
