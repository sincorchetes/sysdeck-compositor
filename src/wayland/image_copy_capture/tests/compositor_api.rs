// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the compositor does with the session it is given: change its constraints, stop it, ask about it

use wayland_server::protocol::wl_shm::Format;

use super::*;
use crate::{
    utils::Size,
    wayland::{fuzz::CaptureResult, image_copy_capture::BufferConstraints},
};

fn constraints(width: i32, height: i32) -> BufferConstraints {
    BufferConstraints {
        size: Size::from((width, height)),
        shm: vec![Format::Argb8888, Format::Xrgb8888],
        dma: None,
    }
}

/// A capture with a frame the client asked to capture and the compositor holds
fn with_a_held_frame() -> (Capture, u32) {
    let mut capture = Capture::new();
    capture.client.capture_will(CaptureResult::Hold);
    let (frame, _) = capture.frame_with_buffer();
    capture.capture(frame);
    capture.events(frame);
    (capture, frame)
}

#[test]
fn new_constraints_are_sent_to_the_client_and_kept() {
    let mut capture = Capture::new();
    capture.events(capture.session);

    capture.client.session_refs()[0].update_constraints(constraints(32, 16));

    assert_eq!(
        capture.events(capture.session),
        vec![
            (BUFFER_SIZE, vec![32, 16]),
            (SHM_FORMAT, vec![ARGB8888]),
            (SHM_FORMAT, vec![XRGB8888]),
            (DONE, vec![]),
        ]
    );
    let kept = capture.client.session_refs()[0].current_constraints().unwrap();
    assert_eq!(kept.size, Size::from((32, 16)));
}

#[test]
fn a_frame_that_is_being_captured_fails_when_the_size_changes() {
    let (mut capture, frame) = with_a_held_frame();

    capture.client.session_refs()[0].update_constraints(constraints(32, 16));

    assert_eq!(capture.events(frame), vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);
}

#[test]
fn a_frame_that_is_being_captured_does_not_fail_when_the_size_stays() {
    let (mut capture, frame) = with_a_held_frame();

    capture.client.session_refs()[0].update_constraints(constraints(64, 64));

    assert_eq!(capture.events(frame), vec![]);
}

#[test]
fn a_frame_that_fails_before_the_capture_is_told_so_when_the_client_asks_for_it() {
    let mut capture = Capture::new();
    let (frame, _) = capture.frame_with_buffer();
    capture.client.session_refs()[0].update_constraints(constraints(32, 16));

    capture.capture(frame);

    assert_eq!(
        capture.events(frame),
        vec![(FAILED, vec![BUFFER_CONSTRAINTS])],
        "a client that asks for a capture has to get a result"
    );
    assert!(capture.client.captured().is_empty());
}

#[test]
fn a_session_that_is_stopped_ignores_new_constraints() {
    let mut capture = Capture::new();
    let reference = capture.client.session_refs()[0].clone();
    capture.client.take_sessions();
    capture.events(capture.session);

    reference.update_constraints(constraints(32, 16));

    assert_eq!(capture.events(capture.session), vec![]);
}

#[test]
fn dropping_the_session_tells_the_client_it_stopped() {
    let mut capture = Capture::new();
    capture.events(capture.session);

    drop(capture.client.take_sessions());

    assert_eq!(capture.events(capture.session), vec![(STOPPED, vec![])]);
}

#[test]
fn stopping_the_session_is_the_same_as_dropping_it() {
    let mut capture = Capture::new();
    capture.events(capture.session);

    for session in capture.client.take_sessions() {
        session.stop();
    }

    assert_eq!(capture.events(capture.session), vec![(STOPPED, vec![])]);
}

#[test]
fn a_frame_that_is_being_captured_fails_as_stopped_when_the_session_is_dropped() {
    let (mut capture, frame) = with_a_held_frame();

    drop(capture.client.take_sessions());

    assert_eq!(capture.events(frame), vec![(FAILED, vec![STOPPED_REASON])]);
}

#[test]
fn a_session_is_alive_until_it_is_stopped() {
    use crate::utils::IsAlive;
    let mut capture = Capture::new();
    let reference = capture.client.session_refs()[0].clone();
    assert!(reference.alive());

    drop(capture.client.take_sessions());

    assert!(!reference.alive());
}

#[test]
fn the_session_remembers_the_source_the_cursor_option_and_its_client() {
    let mut capture = Capture::new();
    let reference = capture.client.session_refs()[0].clone();

    assert!(!reference.draw_cursor());
    assert!(reference.client().is_some());
    assert_eq!(reference.source(), reference.source());

    let manager = capture.client.objects_of("ext_image_copy_capture_manager_v1")[0];
    capture.client.make(manager, 0, &[], &[capture.source(), 1]);
    let painting = capture.client.session_refs();
    assert!(painting[1].draw_cursor());
}

#[test]
fn the_session_keeps_the_data_the_compositor_stores_in_it() {
    let capture = Capture::new();
    let reference = capture.client.session_refs()[0].clone();

    reference.user_data().insert_if_missing(|| 7u32);

    assert_eq!(
        capture.client.session_refs()[0].user_data().get::<u32>(),
        Some(&7)
    );
}

#[test]
fn sessions_are_the_same_when_they_are_the_same_object() {
    let mut capture = Capture::new();
    let manager = capture.client.objects_of("ext_image_copy_capture_manager_v1")[0];
    capture.client.make(manager, 0, &[], &[capture.source(), 0]);
    let refs = capture.client.session_refs();

    assert_eq!(refs[0], refs[0].clone());
    assert_ne!(refs[0], refs[1]);
    let owned = capture.client.take_sessions();
    assert!(owned[0] == refs[0]);
    assert!(owned[0] != refs[1]);
}

#[test]
fn a_session_the_client_destroys_leaves_the_list_and_the_compositor_is_told() {
    let mut capture = Capture::new();
    assert_eq!(capture.client.listed_sessions().0, 1);

    capture.client.send(capture.session, 1, &[]);

    assert_eq!(capture.client.listed_sessions().0, 0);
    assert_eq!(capture.client.destroyed().sessions, 1);
}

#[test]
fn a_session_that_stays_is_not_removed_when_another_is_destroyed() {
    let mut capture = Capture::new();
    let manager = capture.client.objects_of("ext_image_copy_capture_manager_v1")[0];
    let second = capture.client.make(manager, 0, &[], &[capture.source(), 0]);

    capture.client.send(second, 1, &[]);

    assert_eq!(capture.client.listed_sessions().0, 1);
    assert!(capture.client.session_refs()[0].client().is_some());
}

#[test]
fn a_frame_the_client_destroys_is_reported_to_the_compositor() {
    let (mut capture, frame) = with_a_held_frame();

    capture.destroy_frame(frame);

    assert_eq!(capture.client.destroyed().frames, 1);
}

#[test]
fn a_destroyed_frame_leaves_the_session_free_for_another() {
    let (mut capture, frame) = with_a_held_frame();
    capture.destroy_frame(frame);

    capture.create_frame();

    assert_eq!(capture.client.protocol_error(), None);
}
