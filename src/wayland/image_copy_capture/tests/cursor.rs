// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The cursor session: the session of the pointer, and its one capture session

use wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_cursor_session_v1::Error;

use super::*;

#[test]
fn the_capture_session_of_a_cursor_session_tells_the_size_and_the_formats_and_that_it_is_done() {
    let mut capture = Capture::new();
    let cursor = capture.cursor_session();

    let session = capture.capture_session_of(cursor);

    assert_eq!(
        capture.events(session),
        vec![
            (BUFFER_SIZE, vec![64, 64]),
            (SHM_FORMAT, vec![ARGB8888]),
            (DONE, vec![]),
        ]
    );
}

#[test]
fn a_second_capture_session_of_the_same_cursor_session_is_a_protocol_error() {
    let mut capture = Capture::new();
    let cursor = capture.cursor_session();
    capture.capture_session_of(cursor);

    capture.capture_session_of(cursor);

    assert_eq!(
        capture.client.protocol_error(),
        Some((cursor, Error::DuplicateSession as u32))
    );
}

#[test]
fn a_cursor_session_the_compositor_refuses_gives_a_stopped_capture_session() {
    let mut capture = Capture::new();
    capture.client.refuse_captures();
    let cursor = capture.cursor_session();

    let session = capture.capture_session_of(cursor);

    assert_eq!(capture.events(session), vec![(STOPPED, vec![])]);
}

#[test]
fn a_cursor_frame_the_compositor_does_not_answer_fails_as_unknown() {
    let mut capture = Capture::new();
    let cursor = capture.cursor_session();
    let session = capture.capture_session_of(cursor);
    let frame = capture.client.make(session, 0, &[], &[]);
    let buffer = capture.buffer(64, 64, ARGB8888);
    capture.attach(frame, buffer);

    capture.capture(frame);

    assert_eq!(capture.events(frame), vec![(FAILED, vec![UNKNOWN])]);
}

#[test]
fn a_second_frame_of_a_cursor_capture_session_while_the_first_lives_is_a_protocol_error() {
    let mut capture = Capture::new();
    let cursor = capture.cursor_session();
    let session = capture.capture_session_of(cursor);
    capture.client.make(session, 0, &[], &[]);

    capture.client.make(session, 0, &[], &[]);

    assert_eq!(
        capture.client.protocol_error(),
        Some((
            session,
            wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_session_v1::Error::DuplicateFrame as u32
        ))
    );
}
