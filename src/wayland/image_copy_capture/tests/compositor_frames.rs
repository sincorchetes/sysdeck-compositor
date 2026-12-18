// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The frames the compositor holds: which session each one belongs to, and what it can still do with them

use std::time::Duration;

use super::*;
use crate::{
    utils::{Buffer as BufferCoords, Rectangle, Size, Transform},
    wayland::{
        fuzz::CaptureResult,
        image_copy_capture::{BufferConstraints, Frame},
    },
};

fn holding() -> Capture {
    let mut capture = Capture::new();
    capture.client.capture_will(CaptureResult::Hold);
    capture
}

/// A second session on the source of the capture, and the frame of it that was captured
fn second_session(capture: &mut Capture) -> (u32, u32) {
    let manager = capture.client.objects_of("ext_image_copy_capture_manager_v1")[0];
    let session = capture.client.make(manager, 0, &[], &[capture.source(), 0]);
    let frame = capture.client.make(session, 0, &[], &[]);
    let buffer = capture.buffer(64, 64, ARGB8888);
    capture.attach(frame, buffer);
    capture.capture(frame);
    (session, frame)
}

#[test]
fn the_compositor_is_told_which_session_a_frame_belongs_to() {
    let mut capture = holding();
    let (first, _) = capture.frame_with_buffer();
    capture.capture(first);
    second_session(&mut capture);

    let seen = capture.client.captured();

    assert_eq!(seen[0].session, Some(0));
    assert_eq!(seen[1].session, Some(1));
}

#[test]
fn destroying_a_frame_frees_its_session_and_not_the_other_one() {
    let mut capture = holding();
    let (first, _) = capture.frame_with_buffer();
    capture.capture(first);
    let (second_session, second_frame) = second_session(&mut capture);

    capture.destroy_frame(first);

    // the first session is free again; the second one still has its frame
    capture.create_frame();
    assert_eq!(capture.client.protocol_error(), None);
    capture.client.make(second_session, 0, &[], &[]);
    assert_eq!(
        capture.client.protocol_error(),
        Some((
            second_session,
            wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_session_v1::Error::DuplicateFrame as u32
        ))
    );
    let _ = second_frame;
}

#[test]
fn destroying_a_cursor_frame_frees_the_cursor_session() {
    let mut capture = holding();
    let cursor = capture.cursor_session();
    let session = capture.capture_session_of(cursor);
    let frame = capture.client.make(session, 0, &[], &[]);

    capture.destroy_frame(frame);
    capture.client.make(session, 0, &[], &[]);

    assert_eq!(capture.client.protocol_error(), None);
}

#[test]
fn a_frame_the_compositor_holds_says_whether_it_failed() {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    capture.capture(frame);
    assert!(!capture.client.take_held()[0].has_failed());

    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    capture.capture(frame);
    capture.client.session_refs()[0].update_constraints(BufferConstraints {
        size: Size::from((8, 8)),
        shm: vec![],
        dma: None,
    });
    assert!(capture.client.take_held()[0].has_failed());
}

#[test]
fn frames_are_the_same_when_they_are_the_same_object() {
    let mut capture = holding();
    let (first, _) = capture.frame_with_buffer();
    capture.capture(first);
    second_session(&mut capture);
    let held = capture.client.take_held();

    let first_ref = (*held[0]).clone();
    let second_ref = (*held[1]).clone();

    assert!(held[0] == first_ref);
    assert!(held[0] != second_ref);
    assert!(held[1] == second_ref);
    assert_eq!(first_ref, first_ref.clone());
    assert_ne!(first_ref, second_ref);
}

fn success(frame: Frame) {
    frame.success(Transform::Normal, None, Duration::ZERO);
}

#[test]
fn a_frame_that_failed_cannot_be_answered_with_a_success_afterwards() {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    capture.capture(frame);
    capture.client.session_refs()[0].update_constraints(BufferConstraints {
        size: Size::from((8, 8)),
        shm: vec![],
        dma: None,
    });
    assert_eq!(capture.events(frame), vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);

    capture.client.take_held().into_iter().for_each(success);

    assert_eq!(capture.events(frame), vec![], "a frame has one answer");
}

#[test]
fn a_frame_that_is_ready_is_not_failed_when_the_session_stops() {
    let mut capture = Capture::new();
    capture.client.capture_will(CaptureResult::Succeed {
        transform: Transform::Normal,
        damage: Some(vec![Rectangle::<i32, BufferCoords>::new(
            (0, 0).into(),
            (1, 1).into(),
        )]),
        presented: Duration::ZERO,
    });
    let (frame, _) = capture.frame_with_buffer();
    capture.capture(frame);
    assert_eq!(capture.events(frame).last(), Some(&(READY, vec![])));

    drop(capture.client.take_sessions());

    assert_eq!(capture.events(frame), vec![], "nothing comes after ready");
}

#[test]
fn a_session_that_is_gone_leaves_the_list_when_the_state_is_cleaned_up() {
    let mut capture = Capture::new();
    capture.client.take_sessions();
    assert_eq!(capture.client.listed_sessions().0, 1);

    capture.client.clean_up_sessions();

    assert_eq!(capture.client.listed_sessions().0, 0);
}

#[test]
fn a_session_that_is_alive_stays_in_the_list_when_the_state_is_cleaned_up() {
    let mut capture = Capture::new();

    capture.client.clean_up_sessions();

    assert_eq!(capture.client.listed_sessions().0, 1);
}

#[test]
fn the_requests_to_destroy_the_manager_and_the_session_of_a_cursor_do_not_end_the_connection() {
    let mut capture = Capture::new();
    let manager = capture.client.objects_of("ext_image_copy_capture_manager_v1")[0];
    let cursor = capture.cursor_session();
    let session = capture.capture_session_of(cursor);

    capture.client.send(session, 1, &[]);
    capture.client.send(cursor, 0, &[]);
    capture.client.send(manager, 2, &[]);

    assert_eq!(capture.client.protocol_error(), None);
}
