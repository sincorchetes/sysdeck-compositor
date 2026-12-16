// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{
    fs::File,
    os::unix::io::{AsFd, AsRawFd, OwnedFd},
    path::PathBuf,
};

use crate::utils::{DevPath, DeviceFd};

fn open_null() -> OwnedFd {
    File::open("/dev/null").unwrap().into()
}

#[test]
fn a_device_fd_is_equal_to_its_clones_and_to_nothing_else() {
    let first = DeviceFd::from(open_null());
    let second = DeviceFd::from(open_null());

    assert_eq!(first, first.clone());
    assert_ne!(first, second);
    assert_ne!(second, first);
}

#[test]
fn a_device_fd_gives_the_descriptor_it_wraps() {
    let owned = open_null();
    let raw = owned.as_raw_fd();
    let device = DeviceFd::from(owned);

    assert_eq!(device.as_raw_fd(), raw);
    assert_eq!(device.as_fd().as_raw_fd(), raw);
    assert!(raw > 2);
}

#[test]
fn a_device_fd_turns_back_into_an_owned_fd_only_when_it_is_the_last_one() {
    let device = DeviceFd::from(open_null());
    let raw = device.as_raw_fd();
    let clone = device.clone();

    let still_shared: Result<OwnedFd, DeviceFd> = device.try_into();
    let device = still_shared.unwrap_err();
    assert_eq!(device.as_raw_fd(), raw);

    drop(clone);
    let owned: OwnedFd = device.try_into().unwrap();
    assert_eq!(owned.as_raw_fd(), raw);
}

#[test]
fn the_path_of_an_open_device_is_found() {
    let file = File::open("/dev/null").unwrap();
    assert_eq!(file.dev_path(), Some(PathBuf::from("/dev/null")));
    assert_eq!(
        DeviceFd::from(open_null()).dev_path(),
        Some(PathBuf::from("/dev/null"))
    );
}
