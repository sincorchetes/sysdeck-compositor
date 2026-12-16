// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The requests of `wl_shm` and the resizing of a pool

use rustix::pipe::{PipeFlags, pipe_with};
use wayland_server::protocol::wl_shm::Format;

use super::client::{ARGB8888, Harness, INVALID_FD, INVALID_STRIDE, contents_of, memory_file};

const SHM: u32 = 3;

#[test]
fn a_new_client_is_told_the_formats_and_always_the_two_mandatory_ones() {
    let harness = Harness::with_formats([Format::Rgb565]);

    let mut formats = harness.formats.clone();
    formats.sort_unstable();
    let mut expected = [
        Format::Argb8888 as u32,
        Format::Xrgb8888 as u32,
        Format::Rgb565 as u32,
    ];
    expected.sort_unstable();
    assert_eq!(formats, expected);
}

#[test]
fn a_pool_over_a_memory_file_is_created_and_reported_once() {
    let mut harness = Harness::new();

    harness.pool_of(4096);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.pools_created, 1);
}

#[test]
fn a_pool_of_size_zero_is_an_error_on_the_shm_object() {
    let mut harness = Harness::new();

    harness.create_pool(&memory_file(4096), 0);

    let error = harness.error().expect("the client should be told");
    assert_eq!((error.object, error.code), (SHM, INVALID_STRIDE));
    assert_eq!(harness.state.calls.pools_created, 0);
}

#[test]
fn a_pool_of_negative_size_is_an_error() {
    let mut harness = Harness::new();

    harness.create_pool(&memory_file(4096), -1);

    assert_eq!(harness.error().map(|e| e.code), Some(INVALID_STRIDE));
    assert_eq!(harness.state.calls.pools_created, 0);
}

#[test]
fn a_file_that_cannot_be_mapped_is_an_invalid_fd() {
    let mut harness = Harness::new();
    let (reader, _writer) = pipe_with(PipeFlags::CLOEXEC).unwrap();

    harness.create_pool(&reader, 4096);

    let error = harness.error().expect("the client should be told");
    assert_eq!((error.object, error.code), (SHM, INVALID_FD));
    assert!(error.message.starts_with("Failed to mmap fd"), "{error:?}");
    assert_eq!(harness.state.calls.pools_created, 0);
}

#[test]
fn releasing_the_shm_object_is_not_an_error() {
    let mut harness = Harness::new();

    harness.release_shm();

    assert!(harness.error().is_none());
}

#[test]
fn a_pool_can_grow_and_a_buffer_can_then_use_the_new_memory() {
    let mut harness = Harness::new();
    let file = memory_file(8192);
    let pool = harness.create_pool(&file, 4096);

    harness.resize_pool(pool, 8192);
    harness.create_buffer(pool, [4096, 32, 32, 128], ARGB8888);

    assert!(harness.error().is_none());
    let (_, len) = contents_of(&harness.state.calls.buffers[0]);
    assert_eq!(len, 8192);
}

#[test]
fn a_pool_resized_to_its_own_size_is_left_as_it_is() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(4096);

    harness.resize_pool(pool, 4096);

    assert!(harness.error().is_none());
}

#[test]
fn a_pool_cannot_shrink() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(4096);

    harness.resize_pool(pool, 4095);

    let error = harness.error().expect("the client should be told");
    assert_eq!((error.object, error.code), (pool, INVALID_FD));
    assert_eq!(error.message, "cannot shrink wl_shm_pool");
}

#[test]
fn a_pool_resized_to_zero_or_less_is_an_error() {
    for size in [0, -4096] {
        let mut harness = Harness::new();
        let pool = harness.pool_of(4096);

        harness.resize_pool(pool, size);

        let error = harness.error().expect("the client should be told");
        assert_eq!((error.object, error.code), (pool, INVALID_FD));
        assert_eq!(error.message, "invalid wl_shm_pool size");
    }
}
