// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_shm_pool.create_buffer`: what is accepted and what the client is killed for

use proptest::prelude::*;
use wayland_server::protocol::wl_shm::Format;

use super::client::{ARGB8888, Harness, INVALID_FORMAT, INVALID_STRIDE, RGB565, contents_of};

const POOL_SIZE: usize = 4096;

/// A 32x32 argb buffer fills 4096 bytes
const FULL: [i32; 4] = [0, 32, 32, 128];

fn rejected(geometry: [i32; 4], format: u32) -> (u32, String) {
    let mut harness = Harness::new();
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, geometry, format);

    assert!(harness.state.calls.buffers.is_empty());
    let error = harness.error().expect("the client should be told");
    assert_eq!(error.object, pool);
    (error.code, error.message.clone())
}

#[test]
fn a_buffer_that_fills_the_pool_is_made_with_the_geometry_given() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, [64, 8, 4, 40], ARGB8888);

    assert!(harness.error().is_none());
    let (data, len) = contents_of(&harness.state.calls.buffers[0]);
    assert_eq!(
        (data.offset, data.width, data.height, data.stride, data.format),
        (64, 8, 4, 40, Format::Argb8888)
    );
    assert_eq!(len, POOL_SIZE);
}

#[test]
fn a_buffer_that_ends_on_the_last_byte_of_the_pool_is_accepted() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, FULL, ARGB8888);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.buffers.len(), 1);
}

#[test]
fn a_stride_of_exactly_one_row_is_accepted() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, [0, 8, 8, 32], ARGB8888);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.buffers.len(), 1);
}

#[test]
fn a_buffer_one_byte_past_the_end_of_the_pool_is_an_error() {
    let (code, message) = rejected([1, 32, 32, 128], ARGB8888);

    assert_eq!((code, message.as_str()), (INVALID_STRIDE, "offset is too large"));
}

#[test]
fn a_buffer_bigger_than_the_pool_is_an_error() {
    let (code, message) = rejected([0, 32, 33, 128], ARGB8888);

    assert_eq!((code, message.as_str()), (INVALID_STRIDE, "offset is too large"));
}

#[test]
fn a_negative_offset_is_an_error() {
    let (code, message) = rejected([-1, 8, 8, 32], ARGB8888);

    assert_eq!(
        (code, message.as_str()),
        (INVALID_STRIDE, "offset must not be negative")
    );
}

#[test]
fn a_width_or_a_height_of_zero_or_less_is_an_error() {
    for (width, height) in [(0, 8), (8, 0), (-8, 8), (8, -8)] {
        let (code, message) = rejected([0, width, height, 32], ARGB8888);

        assert_eq!(code, INVALID_STRIDE);
        assert_eq!(message, format!("invalid width or height ({width}x{height})"));
    }
}

#[test]
fn a_stride_shorter_than_a_row_is_an_error() {
    let (code, message) = rejected([0, 8, 8, 31], ARGB8888);

    assert_eq!(code, INVALID_STRIDE);
    assert!(
        message.starts_with("width must not be larger than stride"),
        "{message}"
    );
}

#[test]
fn a_stride_that_is_zero_or_negative_is_an_error_and_not_a_division_by_zero() {
    for stride in [0, -32] {
        let (code, _) = rejected([0, 8, 8, stride], ARGB8888);

        assert_eq!(code, INVALID_STRIDE);
    }
}

#[test]
fn a_format_without_a_known_pixel_size_is_an_error_about_the_stride() {
    let (code, message) = rejected([0, 8, 8, 32], 0xdead_beef);

    assert_eq!(code, INVALID_STRIDE);
    assert!(
        message.starts_with("width must not be larger than stride"),
        "{message}"
    );
}

#[test]
fn a_height_that_overflows_the_size_a_stride_allows_is_an_error() {
    let (code, message) = rejected([0, 1, 8, 0x1000_0000], ARGB8888);

    assert_eq!(code, INVALID_STRIDE);
    assert_eq!(message, "height is too large for stride (max 7)");
}

#[test]
fn the_tallest_height_a_stride_allows_is_only_too_big_for_the_pool() {
    let (code, message) = rejected([0, 1, 7, 0x1000_0000], ARGB8888);

    assert_eq!((code, message.as_str()), (INVALID_STRIDE, "offset is too large"));
}

#[test]
fn a_format_the_global_does_not_offer_is_an_invalid_format() {
    let (code, message) = rejected([0, 8, 8, 16], RGB565);

    assert_eq!(code, INVALID_FORMAT);
    assert!(message.contains("not supported"), "{message}");
}

#[test]
fn a_format_added_to_the_global_is_accepted() {
    let mut harness = Harness::with_formats([Format::Rgb565]);
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, [0, 8, 8, 16], RGB565);

    assert!(harness.error().is_none());
    let (data, _) = contents_of(&harness.state.calls.buffers[0]);
    assert_eq!(data.format, Format::Rgb565);
}

#[test]
fn a_format_the_compositor_adds_later_is_accepted() {
    let mut harness = Harness::new();
    harness.update_formats([Format::Rgb565]);
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, [0, 8, 8, 16], RGB565);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.buffers.len(), 1);
}

#[test]
fn a_format_the_compositor_removes_ends_a_client_that_asks_for_it() {
    let mut harness = Harness::with_formats([Format::Rgb565]);
    harness.update_formats([]);
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, [0, 8, 8, 16], RGB565);

    assert_eq!(harness.error().map(|error| error.code), Some(INVALID_FORMAT));
    assert!(harness.state.calls.buffers.is_empty());
}

#[test]
fn the_mandatory_formats_stay_when_the_compositor_updates_the_list() {
    let mut harness = Harness::new();
    harness.update_formats([]);
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, FULL, ARGB8888);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.buffers.len(), 1);
}

#[test]
fn an_error_in_a_buffer_creates_no_buffer_for_the_compositor() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(POOL_SIZE);

    harness.create_buffer(pool, [0, 0, 0, 0], ARGB8888);

    assert!(harness.state.calls.buffers.is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever the client sends, the compositor answers with a buffer inside the pool or with an error
    #[test]
    fn a_buffer_is_made_only_when_it_lies_inside_the_pool(
        offset in any::<i32>(),
        width in any::<i32>(),
        height in any::<i32>(),
        stride in any::<i32>(),
    ) {
        let mut harness = Harness::new();
        let pool = harness.pool_of(POOL_SIZE);

        harness.create_buffer(pool, [offset, width, height, stride], ARGB8888);

        match harness.state.calls.buffers.first() {
            Some(buffer) => {
                prop_assert!(harness.error().is_none());
                let (data, len) = contents_of(buffer);
                let end = i64::from(data.offset) + i64::from(data.stride) * i64::from(data.height);
                prop_assert!(data.offset >= 0 && data.width > 0 && data.height > 0);
                prop_assert!(i64::from(data.stride) >= i64::from(data.width) * 4);
                prop_assert!(end <= len as i64);
            }
            None => prop_assert!(harness.error().is_some()),
        }
    }
}
