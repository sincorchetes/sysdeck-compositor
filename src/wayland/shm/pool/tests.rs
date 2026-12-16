// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the pool: what a client can do to its file must never take the compositor down.

use std::{
    num::NonZeroUsize,
    os::unix::io::OwnedFd,
    panic::{AssertUnwindSafe, catch_unwind},
};

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};

use super::*;

const SIZE: usize = 4096;

/// A pool over a memory file of `size` bytes, and a second handle to that file, which plays the
/// part of the client: it can still change the file after the pool was created.
fn pool_with_file(size: usize) -> (Pool, OwnedFd) {
    let file = memfd_create("shm-pool-test", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, size as u64).unwrap();
    let pool = Pool::new(file.try_clone().unwrap(), NonZeroUsize::new(size).unwrap())
        .unwrap_or_else(|_| panic!("the pool could not be created"));
    (pool, file)
}

#[test]
fn the_pool_reads_what_the_file_has() {
    let (pool, file) = pool_with_file(SIZE);
    rustix::io::pwrite(&file, b"abc", 0).unwrap();

    let first = pool
        .with_data(|ptr, len| {
            assert_eq!(len, SIZE);
            // SAFETY: the map is `len` bytes long and nobody else writes to it in this test.
            unsafe { std::slice::from_raw_parts(ptr, 3).to_vec() }
        })
        .unwrap();

    assert_eq!(first, b"abc");
}

#[test]
fn a_file_truncated_by_the_client_is_an_error_when_reading() {
    let (pool, file) = pool_with_file(SIZE);
    ftruncate(&file, 0).unwrap();

    // Reading a page that the file no longer has raises SIGBUS. The handler must turn it into an
    // error; if it did not, the whole test process would die here.
    // SAFETY: the pointer is the start of the map, which is valid for reads while the closure runs.
    let result = pool.with_data(|ptr, _| unsafe { std::ptr::read_volatile(ptr) });

    assert!(result.is_err());
}

#[test]
fn a_file_truncated_by_the_client_is_an_error_when_writing() {
    let (pool, file) = pool_with_file(SIZE);
    ftruncate(&file, 0).unwrap();

    // SAFETY: the pointer is the start of the map, which is valid for writes while the closure runs.
    let result = pool.with_data_mut(|ptr, _| unsafe { std::ptr::write_volatile(ptr, 1) });

    assert!(result.is_err());
}

#[test]
fn the_pool_can_be_used_again_after_a_sigbus() {
    let (pool, file) = pool_with_file(SIZE);
    ftruncate(&file, 0).unwrap();
    // SAFETY: as above.
    assert!(
        pool.with_data(|ptr, _| unsafe { std::ptr::read_volatile(ptr) })
            .is_err()
    );

    // The handler replaced the broken pages by zeroed ones, so a second access is clean.
    // SAFETY: as above.
    let second = pool.with_data(|ptr, _| unsafe { std::ptr::read_volatile(ptr) });

    assert_eq!(second.ok(), Some(0));
}

#[test]
fn a_panic_inside_the_closure_does_not_block_the_next_access() {
    let (pool, _file) = pool_with_file(SIZE);

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let _ = pool.with_data(|_, _| panic!("a panic inside the closure"));
    }));
    assert!(outcome.is_err());

    // The mark of the SIGBUS handler used to stay set after a panic, and every later access from
    // the same thread then panicked as if it were a nested access.
    assert!(pool.with_data(|_, len| len).is_ok());
}

#[test]
fn a_nested_access_panics_and_leaves_the_pool_usable() {
    let (pool, _file) = pool_with_file(SIZE);

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let _ = pool.with_data(|_, _| pool.with_data(|_, _| ()));
    }));
    assert!(outcome.is_err());

    assert!(pool.with_data(|_, len| len).is_ok());
}

#[test]
fn a_pool_can_grow_but_not_shrink() {
    let (pool, file) = pool_with_file(SIZE);
    ftruncate(&file, 2 * SIZE as u64).unwrap();

    assert!(pool.resize(NonZeroUsize::new(2 * SIZE).unwrap()).is_ok());
    assert_eq!(pool.size(), 2 * SIZE);

    let shrink = pool.resize(NonZeroUsize::new(SIZE).unwrap());
    assert!(matches!(shrink, Err(ResizeError::InvalidSize)));
    assert_eq!(pool.size(), 2 * SIZE);
}
