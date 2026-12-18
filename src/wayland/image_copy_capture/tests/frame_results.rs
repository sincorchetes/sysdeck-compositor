// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the client is told when the compositor answers a frame

use std::time::Duration;

use wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_frame_v1::FailureReason;

use super::*;
use crate::{
    utils::{Buffer as BufferCoords, Rectangle, Transform},
    wayland::fuzz::CaptureResult,
};

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rectangle<i32, BufferCoords> {
    Rectangle::new((x, y).into(), (width, height).into())
}

/// The events of a frame the compositor answers with `result`
fn answered(result: CaptureResult) -> Vec<(u16, Vec<u32>)> {
    let mut capture = Capture::new();
    capture.client.capture_will(result);
    let (frame, _) = capture.frame_with_buffer();
    capture.capture(frame);
    capture.events(frame)
}

#[test]
fn a_success_tells_the_transform_the_damage_the_time_and_then_that_it_is_ready() {
    let events = answered(CaptureResult::Succeed {
        transform: Transform::_270,
        damage: Some(vec![rect(1, 2, 3, 4), rect(5, 6, 7, 8)]),
        presented: Duration::new(3, 9),
    });

    assert_eq!(
        events,
        vec![
            (TRANSFORM, vec![3]),
            (DAMAGE, vec![1, 2, 3, 4]),
            (DAMAGE, vec![5, 6, 7, 8]),
            (PRESENTATION_TIME, vec![0, 3, 9]),
            (READY, vec![]),
        ]
    );
}

#[test]
fn a_success_without_damage_sends_no_damage_event() {
    let events = answered(CaptureResult::Succeed {
        transform: Transform::Normal,
        damage: None,
        presented: Duration::ZERO,
    });

    let opcodes: Vec<u16> = events.iter().map(|(opcode, _)| *opcode).collect();
    assert_eq!(opcodes, [TRANSFORM, PRESENTATION_TIME, READY]);
}

#[test]
fn the_time_of_a_success_is_split_in_the_high_and_low_words_of_the_seconds() {
    let events = answered(CaptureResult::Succeed {
        transform: Transform::Normal,
        damage: None,
        presented: Duration::new(0x1_0000_0002, 999_999_999),
    });

    let time = events
        .iter()
        .find(|(opcode, _)| *opcode == PRESENTATION_TIME)
        .unwrap();
    assert_eq!(time.1, vec![1, 2, 999_999_999]);
}

#[test]
fn a_failure_tells_the_reason_once() {
    for (reason, code) in [
        (FailureReason::Unknown, 0),
        (FailureReason::BufferConstraints, 1),
        (FailureReason::Stopped, 2),
    ] {
        let events = answered(CaptureResult::Fail(reason));

        assert_eq!(events, vec![(FAILED, vec![code])], "{reason:?}");
    }
}

#[test]
fn a_frame_the_compositor_drops_fails_as_unknown() {
    assert_eq!(answered(CaptureResult::Drop), vec![(FAILED, vec![UNKNOWN])]);
}

#[test]
fn a_frame_nobody_asked_to_capture_gets_no_failure() {
    let mut capture = Capture::new();
    capture.client.capture_will(CaptureResult::Drop);
    let (frame, _) = capture.frame_with_buffer();

    assert_eq!(capture.events(frame), vec![]);
}
