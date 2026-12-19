// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the keymap compilation.

use std::{io::Write, os::fd::OwnedFd};

use xkbcommon::xkb;

use super::{MAX_KEYMAP_SIZE, compile_keymap};

/// A file with `contents`, as a client would pass it with the `keymap` request
pub(super) fn file_with(contents: &[u8]) -> OwnedFd {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(contents).unwrap();
    file.into()
}

pub(super) fn a_keymap_text() -> String {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    crate::input::keyboard::XkbConfig::default()
        .compile_keymap(&context)
        .unwrap()
        .get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
}

#[test]
fn a_keymap_the_size_of_its_file_is_compiled() {
    let text = a_keymap_text();
    let fd = file_with(text.as_bytes());

    assert!(compile_keymap(fd, text.len()).is_some());
}

#[test]
fn a_keymap_with_the_nul_that_clients_add_is_compiled() {
    let text = a_keymap_text();
    let mut bytes = text.clone().into_bytes();
    bytes.push(0);
    let fd = file_with(&bytes);

    assert!(compile_keymap(fd, bytes.len()).is_some());
}

#[test]
fn a_size_larger_than_the_file_is_refused_and_does_not_kill_the_process() {
    // the file is two pages of text with no end; the size says there are two more. Reading the
    // missing pages through a mapping is a SIGBUS.
    let fd = file_with(&vec![b'a'; 8192]);

    assert!(compile_keymap(fd, 20_000).is_none());
}

#[test]
fn a_size_beyond_what_any_keymap_needs_is_refused() {
    let fd = file_with(b"xkb_keymap {};");

    assert!(compile_keymap(fd, MAX_KEYMAP_SIZE + 1).is_none());
}

/// A keymap with NULs after it, up to `size` bytes, as a client that rounds the size up sends
fn padded_to(size: usize) -> OwnedFd {
    let mut bytes = a_keymap_text().into_bytes();
    bytes.resize(size, 0);
    file_with(&bytes)
}

#[test]
fn a_keymap_of_the_largest_size_is_compiled() {
    assert!(compile_keymap(padded_to(MAX_KEYMAP_SIZE), MAX_KEYMAP_SIZE).is_some());
}

#[test]
fn a_keymap_one_byte_over_the_largest_size_is_refused_even_if_the_file_has_it_all() {
    assert!(compile_keymap(padded_to(MAX_KEYMAP_SIZE + 1), MAX_KEYMAP_SIZE + 1).is_none());
}
