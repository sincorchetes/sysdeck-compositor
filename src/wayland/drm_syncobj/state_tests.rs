// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The points a surface holds between its commits: what a commit takes and what a merge keeps

use wayland_server::Display;

use super::{
    test_device::{ClientTimeline, gpu},
    *,
};

/// A point on a timeline of its own, and the client's side of that timeline
fn a_point(device: &DrmDeviceFd, point: u64) -> (DrmSyncPoint, ClientTimeline) {
    let client = ClientTimeline::new();
    let timeline = DrmTimeline::new(device, client.fd()).unwrap();
    (DrmSyncPoint { timeline, point }, client)
}

fn state_of(acquire: Option<DrmSyncPoint>, release: Option<DrmSyncPoint>) -> DrmSyncobjCachedState {
    DrmSyncobjCachedState {
        acquire_point: acquire,
        release_point: release,
    }
}

fn numbers(state: &DrmSyncobjCachedState) -> (Option<u64>, Option<u64>) {
    (
        state.acquire_point.as_ref().map(DrmSyncPoint::point),
        state.release_point.as_ref().map(DrmSyncPoint::point),
    )
}

#[test]
fn a_commit_takes_the_points_out_of_the_pending_state() {
    let device = gpu!();
    let display = Display::<()>::new().unwrap();
    let (acquire, _a) = a_point(&device, 1);
    let (release, _r) = a_point(&device, 2);
    let mut pending = state_of(Some(acquire), Some(release));

    let committed = pending.commit(&display.handle());

    assert_eq!(numbers(&committed), (Some(1), Some(2)));
    assert_eq!(numbers(&pending), (None, None));
}

#[test]
fn a_merge_of_both_points_replaces_the_old_ones_and_signals_the_old_release() {
    let device = gpu!();
    let display = Display::<()>::new().unwrap();
    let (old_acquire, _oa) = a_point(&device, 3);
    let (old_release, old_client) = a_point(&device, 7);
    let (acquire, _a) = a_point(&device, 4);
    let (release, _r) = a_point(&device, 8);
    let mut into = state_of(Some(old_acquire), Some(old_release));

    state_of(Some(acquire), Some(release)).merge_into(&mut into, &display.handle());

    assert_eq!(numbers(&into), (Some(4), Some(8)));
    assert_eq!(
        old_client.signaled(),
        7,
        "the release point that was replaced is signaled"
    );
}

#[test]
fn a_merge_into_a_state_without_points_takes_them_and_signals_nothing() {
    let device = gpu!();
    let display = Display::<()>::new().unwrap();
    let (acquire, _a) = a_point(&device, 4);
    let (release, release_client) = a_point(&device, 8);
    let mut into = state_of(None, None);

    state_of(Some(acquire), Some(release)).merge_into(&mut into, &display.handle());

    assert_eq!(numbers(&into), (Some(4), Some(8)));
    assert_eq!(release_client.signaled(), 0);
}

#[test]
fn a_merge_of_one_point_alone_changes_nothing() {
    let device = gpu!();
    let display = Display::<()>::new().unwrap();
    let (old_acquire, _oa) = a_point(&device, 3);
    let (old_release, old_client) = a_point(&device, 7);
    let (acquire, _a) = a_point(&device, 4);
    let (release, _r) = a_point(&device, 8);
    let mut into = state_of(Some(old_acquire), Some(old_release));

    state_of(Some(acquire), None).merge_into(&mut into, &display.handle());
    state_of(None, Some(release)).merge_into(&mut into, &display.handle());

    assert_eq!(numbers(&into), (Some(3), Some(7)));
    assert_eq!(old_client.signaled(), 0);
}
