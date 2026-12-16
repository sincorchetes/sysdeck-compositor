// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{
    fs::File,
    io::{Read, Write},
    os::unix::io::{AsFd, AsRawFd},
};

use rustix::fs::{SealFlags, fcntl_get_seals};

use crate::utils::SealedFile;

fn reopen(sealed: &SealedFile) -> File {
    File::from(sealed.as_fd().try_clone_to_owned().unwrap())
}

#[test]
fn the_file_holds_the_data_it_was_made_with() {
    let sealed = SealedFile::with_data(c"test-data", b"hello keymap").unwrap();

    assert_eq!(sealed.size(), 12);
    let mut text = String::new();
    reopen(&sealed).read_to_string(&mut text).unwrap();
    assert_eq!(text, "hello keymap");
}

#[test]
fn a_c_string_is_stored_with_its_nul_terminator() {
    let sealed = SealedFile::with_content(c"test-content", c"abc").unwrap();

    assert_eq!(sealed.size(), 4);
    let mut bytes = Vec::new();
    reopen(&sealed).read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"abc\0");
}

#[test]
fn empty_data_makes_an_empty_file() {
    let sealed = SealedFile::with_data(c"test-empty", b"").unwrap();

    assert_eq!(sealed.size(), 0);
    let mut bytes = Vec::new();
    reopen(&sealed).read_to_end(&mut bytes).unwrap();
    assert!(bytes.is_empty());
}

#[test]
fn the_file_is_sealed_against_every_change() {
    let sealed = SealedFile::with_data(c"test-seals", b"data").unwrap();

    let seals = fcntl_get_seals(&sealed).unwrap();
    let all = SealFlags::SEAL | SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE;
    assert!(seals.contains(all), "seals are {seals:?}");
}

#[test]
fn a_client_cannot_write_to_or_resize_the_file() {
    let sealed = SealedFile::with_data(c"test-readonly", b"data").unwrap();
    let mut file = reopen(&sealed);

    assert!(file.write_all(b"more").is_err());
    assert!(file.set_len(1).is_err());
    assert!(file.set_len(100).is_err());
}

#[test]
fn the_raw_descriptor_is_the_one_of_the_file() {
    let sealed = SealedFile::with_data(c"test-fd", b"data").unwrap();

    assert_eq!(sealed.as_raw_fd(), sealed.as_fd().as_raw_fd());
    assert!(sealed.as_raw_fd() > 2);
}
