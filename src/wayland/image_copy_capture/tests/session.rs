// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The session: what the client is told when it opens one, and the one frame at a time

use wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_session_v1::Error;

use super::*;

#[test]
fn a_new_session_tells_the_size_and_the_formats_the_compositor_asks_for_and_that_it_is_done() {
    let mut capture = Capture::new();

    let events = capture.events(capture.session);

    assert_eq!(
        events,
        vec![
            (BUFFER_SIZE, vec![64, 64]),
            (SHM_FORMAT, vec![ARGB8888]),
            (DONE, vec![]),
        ]
    );
}

#[test]
fn a_session_the_compositor_refuses_is_stopped() {
    let mut capture = Capture::new();
    capture.client.refuse_captures();
    let manager = capture.client.objects_of("ext_image_copy_capture_manager_v1")[0];

    let session = capture.client.make(manager, 0, &[], &[capture.source(), 0]);

    assert_eq!(capture.events(session), vec![(STOPPED, vec![])]);
}

#[test]
fn a_second_frame_while_the_first_lives_is_a_protocol_error() {
    let mut capture = Capture::new();
    capture.create_frame();

    capture.create_frame();

    assert_eq!(
        capture.client.protocol_error(),
        Some((capture.session, Error::DuplicateFrame as u32))
    );
}

#[test]
fn a_new_frame_after_the_first_was_destroyed_is_allowed() {
    let mut capture = Capture::new();
    let first = capture.create_frame();
    capture.destroy_frame(first);

    capture.create_frame();

    assert_eq!(capture.client.protocol_error(), None);
}

#[test]
fn a_new_frame_after_a_captured_one_is_destroyed_is_allowed() {
    let mut capture = Capture::new();
    let (first, _) = capture.frame_with_buffer();
    capture.capture(first);
    capture.destroy_frame(first);

    capture.create_frame();

    assert_eq!(capture.client.protocol_error(), None);
}
