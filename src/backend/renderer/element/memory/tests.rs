// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the memory buffer

use super::MemoryBuffer;
use crate::backend::allocator::Fourcc;

#[test]
fn resize_to_the_same_number_of_bytes_is_a_change() {
    let mut buffer = MemoryBuffer::new(Fourcc::Abgr8888, (4, 6));
    assert!(buffer.resize((6, 4)));
    assert_eq!(buffer.size(), (6, 4).into());
    assert_eq!(buffer.stride(), 24);
    assert_eq!(buffer.len(), 6 * 4 * 4);
}

#[test]
fn resize_to_the_same_size_is_not_a_change() {
    let mut buffer = MemoryBuffer::new(Fourcc::Abgr8888, (4, 6));
    assert!(!buffer.resize((4, 6)));
}

#[test]
fn resize_to_another_size_changes_the_length() {
    let mut buffer = MemoryBuffer::new(Fourcc::Abgr8888, (4, 6));
    assert!(buffer.resize((2, 2)));
    assert_eq!(buffer.len(), 2 * 2 * 4);
}
