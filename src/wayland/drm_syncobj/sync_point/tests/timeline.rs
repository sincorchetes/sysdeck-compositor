// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A timeline on a device: how it is told from another, queried, replaced onto a new device and let go of

use rustix::io::{Errno, read};

use super::*;

fn is_gone_from(device: &DrmDeviceFd, timeline: &DrmTimeline) -> bool {
    let syncobj = timeline.0.dev_ctx.lock().unwrap().syncobj;
    device
        .syncobj_timeline_query(&[syncobj], &mut [0], false)
        .is_err()
}

#[test]
fn a_timeline_is_equal_to_its_clones_and_to_no_other() {
    let device = gpu!();
    let (timeline, _client) = imported(&device);
    let (other, _other_client) = imported(&device);

    assert_eq!(timeline, timeline.clone());
    assert_ne!(timeline, other);
}

#[test]
fn the_last_point_signaled_is_what_the_timeline_answers() {
    let device = gpu!();
    let (timeline, client) = imported(&device);
    client.signal(4);

    assert_eq!(timeline.query_signalled_point().unwrap(), 4);
}

#[test]
fn a_timeline_that_was_invalidated_cannot_be_asked() {
    let device = gpu!();
    let (timeline, _client) = imported(&device);

    timeline.0.invalidate();

    assert!(timeline.query_signalled_point().is_err());
}

#[test]
fn invalidating_a_timeline_gives_back_its_syncobj_and_wakes_its_eventfds() {
    let device = gpu!();
    let (timeline, _client) = imported(&device);
    let eventfd = point_of(&timeline, 3).eventfd().unwrap();
    assert!(!is_gone_from(&device, &timeline));

    timeline.0.invalidate();

    assert!(is_gone_from(&device, &timeline));
    assert!(timeline.0.dev_ctx.lock().unwrap().event_fds.is_empty());
    assert_eq!(read(&*eventfd, &mut [0u8; 8]), Ok(8));
}

#[test]
fn a_timeline_gives_back_its_syncobj_when_it_is_dropped() {
    let device = gpu!();
    let (timeline, _client) = imported(&device);
    let syncobj = timeline.0.dev_ctx.lock().unwrap().syncobj;
    assert!(device.syncobj_timeline_query(&[syncobj], &mut [0], false).is_ok());

    drop(timeline);

    assert!(
        device
            .syncobj_timeline_query(&[syncobj], &mut [0], false)
            .is_err()
    );
}

#[test]
fn a_timeline_moved_to_a_new_device_still_wakes_its_eventfds_and_lets_go_of_the_old_syncobj() {
    let device = gpu!();
    let new_device = gpu!();
    let (timeline, client) = imported(&device);
    let old_syncobj = timeline.0.dev_ctx.lock().unwrap().syncobj;
    let eventfd = point_of(&timeline, 3).eventfd().unwrap();

    timeline.0.update_device(&new_device).unwrap();

    assert!(
        device
            .syncobj_timeline_query(&[old_syncobj], &mut [0], false)
            .is_err()
    );
    assert_eq!(read(&*eventfd, &mut [0u8; 8]), Err(Errno::AGAIN));
    client.signal(3);
    assert_eq!(read(&*eventfd, &mut [0u8; 8]), Ok(8));
}

#[test]
fn a_timeline_moved_to_a_new_device_does_not_need_the_old_one() {
    let device = gpu!();
    let new_device = gpu!();
    let (timeline, client) = imported(&device);

    timeline.0.update_device(&new_device).unwrap();
    drop(device);

    point_of(&timeline, 6).signal().unwrap();
    assert_eq!(client.signaled(), 6);
}
