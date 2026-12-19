// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a commit with points is told off for: points that are missing, that clash or that go with a buffer
//! the compositor cannot wait for
//!
//! The buffer the client has is a shm one, so a commit that passes every other check ends with
//! `unsupported_buffer`, and that is what tells a commit that was let through from one that was not.

use super::*;

/// A point on one of the two timelines the client imported: the timeline's index and the point
type Point = (usize, u64);

/// The error a commit earns: `None` if the client was not told off
fn commit_with(
    device: &DrmDeviceFd,
    acquire: Option<Point>,
    release: Option<Point>,
    buffer: bool,
) -> Option<u32> {
    let mut syncobj = Syncobj::new(device.clone());
    let (surface, syncobj_surface) = syncobj.surface();
    let (first, _a) = syncobj.timeline();
    let (second, _b) = syncobj.timeline();
    let timelines = [first, second];
    if let Some((timeline, point)) = acquire {
        syncobj.set_acquire(syncobj_surface, timelines[timeline], point);
    }
    if let Some((timeline, point)) = release {
        syncobj.set_release(syncobj_surface, timelines[timeline], point);
    }

    if buffer {
        syncobj.attach_and_commit(surface);
    } else {
        syncobj.commit(surface);
    }

    syncobj.client.protocol_error().map(|(object, code)| {
        assert_eq!(object, syncobj_surface, "the error is the syncobj surface's");
        code
    })
}

#[test]
fn a_commit_without_points_is_left_alone() {
    let device = gpu!();
    assert_eq!(commit_with(&device, None, None, true), None);
    assert_eq!(commit_with(&device, None, None, false), None);
}

#[test]
fn an_acquire_point_without_a_buffer_is_told_off() {
    let device = gpu!();
    assert_eq!(commit_with(&device, Some((0, 1)), None, false), Some(NO_BUFFER));
    assert_eq!(
        commit_with(&device, Some((0, 1)), Some((0, 2)), false),
        Some(NO_BUFFER)
    );
}

#[test]
fn an_acquire_point_without_a_release_point_is_told_off() {
    let device = gpu!();
    assert_eq!(
        commit_with(&device, Some((0, 1)), None, true),
        Some(NO_RELEASE_POINT)
    );
}

#[test]
fn a_release_point_without_an_acquire_point_is_told_off() {
    let device = gpu!();
    assert_eq!(
        commit_with(&device, None, Some((0, 2)), true),
        Some(NO_ACQUIRE_POINT)
    );
    assert_eq!(
        commit_with(&device, None, Some((0, 2)), false),
        Some(NO_ACQUIRE_POINT)
    );
}

#[test]
fn a_release_point_that_does_not_come_after_the_acquire_point_of_its_timeline_is_told_off() {
    let device = gpu!();
    assert_eq!(
        commit_with(&device, Some((0, 5)), Some((0, 5)), true),
        Some(CONFLICTING_POINTS)
    );
    assert_eq!(
        commit_with(&device, Some((0, 5)), Some((0, 4)), true),
        Some(CONFLICTING_POINTS)
    );
}

#[test]
fn points_that_do_not_clash_pass_to_the_check_of_the_buffer() {
    let device = gpu!();
    // one past the acquire point on the same timeline
    assert_eq!(
        commit_with(&device, Some((0, 5)), Some((0, 6)), true),
        Some(UNSUPPORTED_BUFFER)
    );
    // on two timelines the numbers have nothing to do with each other
    assert_eq!(
        commit_with(&device, Some((0, 5)), Some((1, 4)), true),
        Some(UNSUPPORTED_BUFFER)
    );
    assert_eq!(
        commit_with(&device, Some((0, 5)), Some((1, 5)), true),
        Some(UNSUPPORTED_BUFFER)
    );
}
