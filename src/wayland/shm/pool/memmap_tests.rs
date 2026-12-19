// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the memory map of a pool: which pointers it holds, what the SIGBUS handler does to it
//! and that it is given back

use std::{num::NonZeroUsize, os::fd::OwnedFd};

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};

use super::*;

const SIZE: usize = 4096;

/// A map over a memory file of one page, and the file
fn map_named(name: &str) -> (MemMap, OwnedFd) {
    let file = memfd_create(name, MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, SIZE as u64).unwrap();
    let map = MemMap::new(file.as_fd(), NonZeroUsize::new(SIZE).unwrap()).unwrap();
    (map, file)
}

/// Whether this process has a map of the memory file called `name`
fn has_a_map_of(name: &str) -> bool {
    std::fs::read_to_string("/proc/self/maps")
        .unwrap()
        .lines()
        .any(|line| line.contains(&format!("/memfd:{name}")))
}

#[test]
fn a_map_holds_the_pointers_from_its_first_byte_to_its_last() {
    let (map, _file) = map_named("shm-contains");

    assert!(map.contains(map.ptr));
    assert!(map.contains(map.ptr.wrapping_add(SIZE - 1)));
}

#[test]
fn a_map_does_not_hold_the_byte_after_its_end() {
    let (map, _file) = map_named("shm-contains-end");

    assert!(!map.contains(map.ptr.wrapping_add(SIZE)));
}

#[test]
fn a_map_does_not_hold_the_byte_before_its_start() {
    let (map, _file) = map_named("shm-contains-start");

    assert!(!map.contains(map.ptr.wrapping_sub(1)));
}

#[test]
fn nullifying_a_map_replaces_its_pages_by_zeroed_ones_and_leaves_the_file() {
    let (map, file) = map_named("shm-nullify");
    // SAFETY: the map is `SIZE` bytes long and nothing else uses it in this test.
    unsafe { map.ptr.write_volatile(0xAB) };

    assert!(map.nullify().is_ok());

    // SAFETY: as above.
    assert_eq!(unsafe { map.ptr.read_volatile() }, 0);
    let mut byte = [0u8];
    rustix::io::pread(&file, &mut byte, 0).unwrap();
    assert_eq!(byte, [0xAB], "the client's file is not touched");
}

#[test]
fn a_map_is_given_back_when_it_is_dropped() {
    let (map, _file) = map_named("shm-drop");
    assert!(has_a_map_of("shm-drop"));

    drop(map);

    assert!(!has_a_map_of("shm-drop"));
}
