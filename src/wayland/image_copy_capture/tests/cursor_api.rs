// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the compositor does with a cursor session: where the cursor is, where it points, when it stops

use wayland_server::protocol::wl_shm::Format;

use super::*;
use crate::{
    utils::{Buffer as BufferCoords, IsAlive, Point, Size},
    wayland::{fuzz::CaptureResult, image_copy_capture::BufferConstraints},
};

const ENTER: u16 = 0;
const LEAVE: u16 = 1;
const POSITION: u16 = 2;
const HOTSPOT: u16 = 3;

fn at(x: i32, y: i32) -> Point<i32, BufferCoords> {
    Point::from((x, y))
}

fn constraints(width: i32, height: i32) -> BufferConstraints {
    BufferConstraints {
        size: Size::from((width, height)),
        shm: vec![Format::Argb8888],
        dma: None,
    }
}

/// A capture with a cursor session and the capture session of it
fn with_a_cursor_session() -> (Capture, u32, u32) {
    let mut capture = Capture::new();
    let cursor = capture.cursor_session();
    let session = capture.capture_session_of(cursor);
    capture.events(session);
    (capture, cursor, session)
}

#[test]
fn the_cursor_entering_tells_the_hotspot_and_the_position() {
    let (mut capture, cursor, _) = with_a_cursor_session();

    capture.client.cursor_session_refs()[0].set_cursor_pos(Some(at(10, 20)));

    assert_eq!(
        capture.events(cursor),
        vec![(ENTER, vec![]), (HOTSPOT, vec![0, 0]), (POSITION, vec![10, 20])]
    );
    assert!(capture.client.cursor_session_refs()[0].has_cursor());
}

#[test]
fn the_cursor_moving_tells_only_the_position_and_staying_tells_nothing() {
    let (mut capture, cursor, _) = with_a_cursor_session();
    let session = capture.client.cursor_session_refs()[0].clone();
    session.set_cursor_pos(Some(at(10, 20)));
    capture.events(cursor);

    session.set_cursor_pos(Some(at(11, 21)));
    assert_eq!(capture.events(cursor), vec![(POSITION, vec![11, 21])]);

    session.set_cursor_pos(Some(at(11, 21)));
    assert_eq!(capture.events(cursor), vec![]);
}

#[test]
fn the_cursor_leaving_is_told_once() {
    let (mut capture, cursor, _) = with_a_cursor_session();
    let session = capture.client.cursor_session_refs()[0].clone();
    session.set_cursor_pos(Some(at(10, 20)));
    capture.events(cursor);

    session.set_cursor_pos(None);
    assert_eq!(capture.events(cursor), vec![(LEAVE, vec![])]);
    assert!(!session.has_cursor());

    session.set_cursor_pos(None);
    assert_eq!(capture.events(cursor), vec![]);
}

#[test]
fn a_cursor_that_is_not_there_and_is_told_to_leave_says_nothing() {
    let (mut capture, cursor, _) = with_a_cursor_session();

    capture.client.cursor_session_refs()[0].set_cursor_pos(None);

    assert_eq!(capture.events(cursor), vec![]);
}

#[test]
fn the_hotspot_is_told_while_the_cursor_is_there_and_when_it_enters_if_it_was_not() {
    let (mut capture, cursor, _) = with_a_cursor_session();
    let session = capture.client.cursor_session_refs()[0].clone();

    session.set_cursor_hotspot(at(3, 4));
    assert_eq!(capture.events(cursor), vec![], "no cursor, nothing to tell");

    session.set_cursor_pos(Some(at(10, 20)));
    assert_eq!(
        capture.events(cursor),
        vec![(ENTER, vec![]), (HOTSPOT, vec![3, 4]), (POSITION, vec![10, 20])]
    );

    session.set_cursor_hotspot(at(5, 6));
    assert_eq!(capture.events(cursor), vec![(HOTSPOT, vec![5, 6])]);

    session.set_cursor_hotspot(at(5, 6));
    assert_eq!(
        capture.events(cursor),
        vec![],
        "the same hotspot is not told again"
    );
}

#[test]
fn the_constraints_go_to_the_capture_session_once_the_client_has_one() {
    let (mut capture, _, session) = with_a_cursor_session();

    capture.client.cursor_session_refs()[0].update_constraints(constraints(16, 16));

    assert_eq!(
        capture.events(session),
        vec![
            (BUFFER_SIZE, vec![16, 16]),
            (SHM_FORMAT, vec![ARGB8888]),
            (DONE, vec![])
        ]
    );
    let kept = capture.client.cursor_session_refs()[0]
        .current_constraints()
        .unwrap();
    assert_eq!(kept.size, Size::from((16, 16)));
}

#[test]
fn the_constraints_wait_for_the_capture_session_when_the_client_has_none_yet() {
    let mut capture = Capture::new();
    let cursor = capture.cursor_session();

    capture.client.cursor_session_refs()[0].update_constraints(constraints(16, 16));
    let session = capture.capture_session_of(cursor);

    assert_eq!(
        capture.events(session),
        vec![
            (BUFFER_SIZE, vec![16, 16]),
            (SHM_FORMAT, vec![ARGB8888]),
            (DONE, vec![])
        ]
    );
}

#[test]
fn a_cursor_frame_that_is_being_captured_fails_when_the_size_changes_and_not_when_it_stays() {
    let (mut capture, _, session) = with_a_cursor_session();
    capture.client.capture_will(CaptureResult::Hold);
    let frame = capture.client.make(session, 0, &[], &[]);
    let buffer = capture.buffer(64, 64, ARGB8888);
    capture.attach(frame, buffer);
    capture.capture(frame);
    capture.events(frame);

    capture.client.cursor_session_refs()[0].update_constraints(constraints(64, 64));
    assert_eq!(capture.events(frame), vec![], "the same size");

    capture.client.cursor_session_refs()[0].update_constraints(constraints(16, 16));
    assert_eq!(capture.events(frame), vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);
}

#[test]
fn dropping_the_cursor_session_tells_the_capture_session_it_stopped_and_fails_its_frame() {
    let (mut capture, _, session) = with_a_cursor_session();
    capture.client.capture_will(CaptureResult::Hold);
    let frame = capture.client.make(session, 0, &[], &[]);
    let buffer = capture.buffer(64, 64, ARGB8888);
    capture.attach(frame, buffer);
    capture.capture(frame);
    capture.events(frame);
    let reference = capture.client.cursor_session_refs()[0].clone();
    assert!(reference.alive());

    drop(capture.client.take_cursor_sessions());

    let messages = capture.client.messages();
    assert_eq!(events_in(&messages, session), vec![(STOPPED, vec![])]);
    assert_eq!(events_in(&messages, frame), vec![(FAILED, vec![STOPPED_REASON])]);
    assert!(!reference.alive());
}

#[test]
fn stopping_a_cursor_session_is_the_same_as_dropping_it() {
    let (mut capture, _, session) = with_a_cursor_session();

    for cursor_session in capture.client.take_cursor_sessions() {
        cursor_session.stop();
    }

    assert_eq!(capture.events(session), vec![(STOPPED, vec![])]);
}

#[test]
fn a_stopped_cursor_session_ignores_new_constraints_and_new_positions() {
    let (mut capture, cursor, session) = with_a_cursor_session();
    let reference = capture.client.cursor_session_refs()[0].clone();
    drop(capture.client.take_cursor_sessions());
    capture.events(session);
    capture.events(cursor);

    reference.update_constraints(constraints(16, 16));

    assert_eq!(capture.events(session), vec![]);
}

#[test]
fn the_cursor_session_knows_its_pointer_its_source_its_client_and_its_data() {
    let (capture, _, _) = with_a_cursor_session();
    let reference = capture.client.cursor_session_refs()[0].clone();

    assert!(reference.client().is_some());
    assert_eq!(reference.source(), reference.source());
    assert_eq!(reference.pointer(), reference.pointer());
    reference.user_data().insert_if_missing(|| 9u32);
    assert_eq!(
        capture.client.cursor_session_refs()[0].user_data().get::<u32>(),
        Some(&9)
    );
}

#[test]
fn cursor_sessions_are_the_same_when_they_are_the_same_object() {
    let mut capture = Capture::new();
    capture.cursor_session();
    capture.cursor_session();
    let refs = capture.client.cursor_session_refs();

    assert_eq!(refs[0], refs[0].clone());
    assert_ne!(refs[0], refs[1]);
    let owned = capture.client.take_cursor_sessions();
    assert!(owned[0] == refs[0]);
    assert!(owned[0] != refs[1]);
}

#[test]
fn a_cursor_session_the_client_destroys_leaves_the_list_and_the_compositor_is_told() {
    let mut capture = Capture::new();
    let cursor = capture.cursor_session();
    assert_eq!(capture.client.listed_sessions().1, 1);

    capture.client.send(cursor, 0, &[]);

    assert_eq!(capture.client.listed_sessions().1, 0);
    assert_eq!(capture.client.destroyed().cursor_sessions, 1);
}

#[test]
fn destroying_one_cursor_session_leaves_the_other_listed() {
    let mut capture = Capture::new();
    let first = capture.cursor_session();
    capture.cursor_session();

    capture.client.send(first, 0, &[]);

    assert_eq!(capture.client.listed_sessions().1, 1);
}
