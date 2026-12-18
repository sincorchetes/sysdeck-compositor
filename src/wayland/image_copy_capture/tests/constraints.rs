// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A buffer has to meet what the compositor asked for, or the frame fails

use wayland_server::protocol::wl_buffer::WlBuffer;

use super::*;
use crate::wayland::fuzz::CaptureResult;

/// What happens to a frame with a buffer of `width` by `height` in `format`: whether the compositor was
/// asked to capture it, and the events the frame got
fn capture_with(width: i32, height: i32, format: u32) -> (bool, Vec<(u16, Vec<u32>)>) {
    let mut capture = Capture::new();
    capture.client.capture_will(CaptureResult::Fail(
        wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_frame_v1::FailureReason::Unknown,
    ));
    let frame = capture.create_frame();
    let buffer = capture.buffer(width, height, format);
    capture.attach(frame, buffer);
    capture.capture(frame);
    let events = capture.events(frame);
    (!capture.client.captured().is_empty(), events)
}

#[test]
fn a_buffer_of_the_size_and_format_asked_is_given_to_the_compositor() {
    let (asked, _) = capture_with(64, 64, ARGB8888);

    assert!(asked);
}

#[test]
fn a_buffer_larger_than_asked_is_accepted_too() {
    assert!(capture_with(65, 64, ARGB8888).0);
    assert!(capture_with(64, 65, ARGB8888).0);
    assert!(capture_with(100, 100, ARGB8888).0);
}

#[test]
fn a_buffer_one_pixel_too_narrow_fails_the_frame() {
    let (asked, events) = capture_with(63, 64, ARGB8888);

    assert!(!asked);
    assert_eq!(events, vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);
}

#[test]
fn a_buffer_one_pixel_too_short_fails_the_frame() {
    let (asked, events) = capture_with(64, 63, ARGB8888);

    assert!(!asked);
    assert_eq!(events, vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);
}

#[test]
fn a_buffer_in_a_format_that_was_not_offered_fails_the_frame() {
    let (asked, events) = capture_with(64, 64, XRGB8888);

    assert!(!asked);
    assert_eq!(events, vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);
}

#[test]
fn a_buffer_that_is_not_a_shm_or_dma_buffer_fails_the_frame() {
    let mut capture = Capture::new();
    let frame = capture.create_frame();
    // a `wl_buffer` of the single pixel manager: neither shm nor dmabuf
    let manager = capture.client.objects_of("wp_single_pixel_buffer_manager_v1")[0];
    let buffer: u32 = capture.client.make(manager, 1, &[], &[0, 0, 0, 0]);
    let _: WlBuffer = capture.client.resource(buffer);
    capture.attach(frame, buffer);

    capture.capture(frame);

    assert_eq!(capture.events(frame), vec![(FAILED, vec![BUFFER_CONSTRAINTS])]);
    assert!(capture.client.captured().is_empty());
}
