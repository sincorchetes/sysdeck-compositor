// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The blocker and the event source of a point: a commit waits until the point is signaled

use std::time::Duration;

use calloop::EventLoop;

use super::*;
use crate::wayland::drm_syncobj::supports_syncobj_eventfd;

#[test]
fn a_blocker_holds_the_commit_until_the_event_source_ran_for_a_signaled_point() {
    let device = gpu!();
    let (timeline, client) = imported(&device);
    let (blocker, source) = point_of(&timeline, 3).generate_blocker().unwrap();
    let mut event_loop = EventLoop::<bool>::try_new().unwrap();
    event_loop
        .handle()
        .insert_source(source, |(), _, ran| {
            *ran = true;
            Ok(())
        })
        .unwrap();
    let mut ran = false;

    event_loop.dispatch(Duration::ZERO, &mut ran).unwrap();
    assert!(!ran);
    assert!(matches!(blocker.state(), BlockerState::Pending));

    client.signal(3);
    event_loop.dispatch(Duration::from_millis(500), &mut ran).unwrap();
    assert!(ran);
    assert!(matches!(blocker.state(), BlockerState::Released));
}

#[test]
fn a_device_that_waits_on_syncobjs_is_told_from_one_that_does_not() {
    let device = gpu!();
    let not_a_drm_device = std::fs::File::open("/dev/null").unwrap();
    let not_a_gpu = DrmDeviceFd::new(crate::utils::DeviceFd::from(OwnedFd::from(not_a_drm_device)));

    assert!(supports_syncobj_eventfd(&device));
    assert!(!supports_syncobj_eventfd(&not_a_gpu));
}
