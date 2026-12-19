// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a point can do: signal, wait, be exported and imported, and tell an eventfd

use rustix::io::{Errno, FdFlags, fcntl_getfd, read};

use super::*;

/// How many bytes an eventfd gives when it is read
const EVENTFD_WORD: usize = 8;

fn read_eventfd(fd: &OwnedFd) -> Result<usize, Errno> {
    read(fd, &mut [0u8; EVENTFD_WORD])
}

#[test]
fn a_point_knows_its_number_and_its_timeline() {
    let device = gpu!();
    let (timeline, _client) = imported(&device);

    let point = point_of(&timeline, 7);

    assert_eq!(point.point(), 7);
    assert_eq!(point.timeline(), &timeline);
}

#[test]
fn signaling_a_point_moves_the_timeline_to_it() {
    let device = gpu!();
    let (timeline, client) = imported(&device);

    point_of(&timeline, 5).signal().unwrap();

    assert_eq!(client.signaled(), 5);
}

#[test]
fn a_point_is_signaled_when_the_timeline_reached_it() {
    let device = gpu!();
    let (timeline, client) = imported(&device);
    client.signal(5);

    assert!(Fence::is_signaled(&point_of(&timeline, 4)));
    assert!(Fence::is_signaled(&point_of(&timeline, 5)));
    assert!(!Fence::is_signaled(&point_of(&timeline, 6)));
}

#[test]
fn waiting_for_a_point_that_was_signaled_is_done_and_for_one_that_was_not_is_an_error() {
    let device = gpu!();
    let (timeline, client) = imported(&device);
    client.signal(5);

    assert!(point_of(&timeline, 5).wait(1).is_ok());
    assert!(point_of(&timeline, 6).wait(1).is_err());
    assert!(Fence::wait(&point_of(&timeline, 5)).is_ok());
}

#[test]
fn nothing_can_be_done_with_a_point_after_its_timeline_was_invalidated() {
    let device = gpu!();
    let (timeline, client) = imported(&device);
    client.signal(5);
    timeline.0.invalidate();
    let point = point_of(&timeline, 5);

    assert!(point.signal().is_err());
    assert!(point.wait(1).is_err());
    assert!(Fence::wait(&point).is_err());
    assert!(point.eventfd().is_err());
    assert!(point.export_sync_file().is_err());
    assert!(!Fence::is_signaled(&point));
}

#[test]
fn a_signaled_point_is_exported_as_a_sync_file_and_imported_on_another_timeline() {
    let device = gpu!();
    let (from, client) = imported(&device);
    let (to, other_client) = imported(&device);
    client.signal(3);
    let point = point_of(&from, 3);
    assert!(Fence::is_exportable(&point));

    let sync_file = Fence::export(&point).expect("a signaled point is exported");
    point_of(&to, 9).import_sync_file(sync_file.as_fd()).unwrap();

    assert_eq!(other_client.signaled(), 9);
}

#[test]
fn an_eventfd_is_nonblocking_closed_on_exec_and_ready_when_the_point_is_signaled() {
    let device = gpu!();
    let (timeline, client) = imported(&device);
    let eventfd = point_of(&timeline, 2).eventfd().unwrap();

    assert!(fcntl_getfd(&*eventfd).unwrap().contains(FdFlags::CLOEXEC));
    assert_eq!(read_eventfd(&eventfd), Err(Errno::AGAIN));
    client.signal(2);

    assert_eq!(read_eventfd(&eventfd), Ok(EVENTFD_WORD));
}
