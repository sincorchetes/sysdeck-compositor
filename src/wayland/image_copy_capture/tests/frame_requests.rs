// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a client does to a frame before and after it asks for the capture

use wayland_server::protocol::wl_buffer::WlBuffer;

use super::{super::frame::MAX_FRAME_DAMAGE, *};
use crate::{
    utils::{Buffer as BufferCoords, Rectangle},
    wayland::fuzz::{CaptureResult, SeenFrame},
};

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rectangle<i32, BufferCoords> {
    Rectangle::new((x, y).into(), (width, height).into())
}

/// A capture whose compositor keeps the frames it is given, to look at them
fn holding() -> Capture {
    let mut capture = Capture::new();
    capture.client.capture_will(CaptureResult::Hold);
    capture
}

#[test]
fn a_capture_without_a_buffer_fails_the_frame_and_the_compositor_is_not_asked() {
    let mut capture = holding();
    let frame = capture.create_frame();

    capture.capture(frame);

    assert_eq!(capture.events(frame), vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);
    assert!(capture.client.captured().is_empty());
}

#[test]
fn the_compositor_gets_the_buffer_the_client_attached() {
    let mut capture = holding();
    let (frame, buffer) = capture.frame_with_buffer();

    capture.capture(frame);

    assert_eq!(
        capture.client.captured(),
        vec![SeenFrame {
            session: Some(0),
            buffer,
            damage: vec![]
        }]
    );
}

#[test]
fn the_last_buffer_attached_before_the_capture_is_the_one_the_compositor_gets() {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    let second = capture.buffer(64, 64, ARGB8888);
    capture.attach(frame, second);

    capture.capture(frame);

    assert_eq!(capture.client.captured()[0].buffer, second);
}

#[test]
fn the_damage_the_client_marks_reaches_the_compositor_in_order() {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    capture.damage(frame, 1, 2, 3, 4);
    capture.damage(frame, 0, 0, 1, 1);

    capture.capture(frame);

    assert_eq!(
        capture.client.captured()[0].damage,
        vec![rect(1, 2, 3, 4), rect(0, 0, 1, 1)]
    );
}

#[test]
fn damage_that_is_negative_or_empty_is_left_out() {
    for (x, y, width, height) in [
        (-1, 0, 5, 5),
        (0, -1, 5, 5),
        (0, 0, 0, 5),
        (0, 0, 5, 0),
        (0, 0, -1, 5),
        (0, 0, 5, -1),
    ] {
        let mut capture = holding();
        let (frame, _) = capture.frame_with_buffer();

        capture.damage(frame, x, y, width, height);
        capture.capture(frame);

        assert!(
            capture.client.captured()[0].damage.is_empty(),
            "{x},{y} {width}x{height}"
        );
    }
}

/// Marks `count` rectangles of one pixel, each at its own place, and captures the frame
fn captured_damage_after(count: usize) -> Vec<Rectangle<i32, BufferCoords>> {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    for x in 0..count as i32 {
        capture.damage(frame, x, 0, 1, 1);
    }
    capture.capture(frame);
    capture.client.captured()[0].damage.clone()
}

#[test]
fn the_last_rectangle_the_damage_cap_allows_is_still_kept() {
    let damage = captured_damage_after(MAX_FRAME_DAMAGE);

    assert_eq!(damage.len(), MAX_FRAME_DAMAGE);
    assert_eq!(damage.last(), Some(&rect(MAX_FRAME_DAMAGE as i32 - 1, 0, 1, 1)));
}

#[test]
fn one_rectangle_more_than_the_damage_cap_makes_the_damage_the_whole_buffer() {
    assert_eq!(
        captured_damage_after(MAX_FRAME_DAMAGE + 1),
        vec![rect(0, 0, 64, 64)]
    );
}

#[test]
fn damage_marked_once_the_whole_buffer_is_damaged_is_left_out() {
    assert_eq!(
        captured_damage_after(MAX_FRAME_DAMAGE * 4 + 7),
        vec![rect(0, 0, 64, 64)]
    );
}

#[test]
fn a_buffer_attached_after_the_capture_does_not_replace_the_one_being_captured() {
    let mut capture = holding();
    let (frame, buffer) = capture.frame_with_buffer();
    capture.capture(frame);
    let later = capture.buffer(64, 64, ARGB8888);

    capture.attach(frame, later);

    assert_eq!(capture.client.held_frames()[0].buffer, buffer);
}

#[test]
fn damage_marked_after_the_capture_is_left_out() {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    capture.damage(frame, 1, 1, 2, 2);
    capture.capture(frame);

    capture.damage(frame, 5, 5, 6, 6);

    assert_eq!(capture.client.held_frames()[0].damage, vec![rect(1, 1, 2, 2)]);
}

#[test]
fn a_second_capture_of_the_same_frame_asks_nothing_of_the_compositor() {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();

    capture.capture(frame);
    capture.capture(frame);

    assert_eq!(capture.client.captured().len(), 1);
}

#[test]
fn a_frame_the_client_destroys_while_it_is_held_does_not_end_the_connection() {
    let mut capture = holding();
    let (frame, _) = capture.frame_with_buffer();
    capture.capture(frame);

    capture.destroy_frame(frame);

    assert_eq!(capture.client.protocol_error(), None);
}

#[test]
fn the_buffer_of_a_frame_is_a_wl_buffer_of_the_client() {
    let mut capture = holding();
    let (_, buffer) = capture.frame_with_buffer();

    let _: WlBuffer = capture.client.resource(buffer);
}
