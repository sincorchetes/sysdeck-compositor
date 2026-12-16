// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The order in which a client destroys its pools and buffers, and the compositor is told

use super::client::{ARGB8888, Harness, contents_of};

const SIZE: usize = 4096;
const FULL: [i32; 4] = [0, 32, 32, 128];

#[test]
fn destroying_a_pool_tells_the_compositor_once() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(SIZE);

    harness.destroy_pool(pool);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.pools_destroyed, 1);
    assert_eq!(harness.state.calls.buffers_destroyed, 0);
}

#[test]
fn a_buffer_still_reads_after_its_pool_is_destroyed() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(SIZE);
    harness.create_buffer(pool, FULL, ARGB8888);

    harness.destroy_pool(pool);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.pools_destroyed, 1);
    assert_eq!(harness.state.calls.buffers_destroyed, 0);
    assert_eq!(contents_of(&harness.state.calls.buffers[0]).1, SIZE);
}

#[test]
fn destroying_a_buffer_tells_the_compositor_and_leaves_the_pool_alone() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(SIZE);
    let buffer = harness.create_buffer(pool, FULL, ARGB8888);

    harness.destroy_buffer(buffer);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.buffers_destroyed, 1);
    assert_eq!(harness.state.calls.pools_destroyed, 0);
    harness.create_buffer(pool, FULL, ARGB8888);
    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.buffers.len(), 2);
}

#[test]
fn a_buffer_destroyed_after_its_pool_is_not_an_error() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(SIZE);
    let buffer = harness.create_buffer(pool, FULL, ARGB8888);
    harness.destroy_pool(pool);

    harness.destroy_buffer(buffer);

    assert!(harness.error().is_none());
    assert_eq!(harness.state.calls.buffers_destroyed, 1);
}

#[test]
fn a_client_that_goes_away_ends_every_pool_and_buffer_it_had() {
    let mut harness = Harness::new();
    let pool = harness.pool_of(SIZE);
    harness.create_buffer(pool, FULL, ARGB8888);
    harness.create_buffer(pool, FULL, ARGB8888);
    harness.pool_of(SIZE);

    let state = harness.disconnect();

    assert_eq!(state.calls.pools_destroyed, 2);
    assert_eq!(state.calls.buffers_destroyed, 2);
}
