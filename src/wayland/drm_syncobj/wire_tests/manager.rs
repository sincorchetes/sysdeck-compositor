// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The manager: who sees it, the timelines it imports and the syncobj surfaces it makes

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_protocols::wp::linux_drm_syncobj::v1::server::wp_linux_drm_syncobj_timeline_v1::WpLinuxDrmSyncobjTimelineV1;

use super::*;

#[test]
fn the_manager_is_offered_to_a_client() {
    let client = FuzzClient::new();

    assert_eq!(client.objects_of(MANAGER).len(), 1);
}

#[test]
fn the_manager_can_be_destroyed() {
    let mut client = FuzzClient::new();
    let manager = client.objects_of(MANAGER)[0];

    client.send(manager, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
}

#[test]
fn a_file_that_is_not_a_syncobj_is_an_invalid_timeline() {
    let mut client = FuzzClient::new();
    let manager = client.objects_of(MANAGER)[0];
    let file = memfd_create("not-a-syncobj", MemfdFlags::CLOEXEC).unwrap();

    client.make_with_fds(manager, IMPORT_TIMELINE, &[], &[], &[file]);

    assert_eq!(client.protocol_error(), Some((manager, INVALID_TIMELINE)));
}

#[test]
fn an_imported_timeline_is_listed_and_the_compositor_is_told() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);

    let (timeline, _made) = syncobj.timeline();

    assert!(syncobj.client.has_object::<WpLinuxDrmSyncobjTimelineV1>(timeline));
    assert_eq!(syncobj.client.listed_timelines(), 1);
    assert_eq!(syncobj.client.timeline_calls(), (1, 0));
}

#[test]
fn a_destroyed_timeline_is_taken_off_the_list_and_the_compositor_is_told() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (timeline, _made) = syncobj.timeline();

    syncobj.client.send(timeline, DESTROY, &[]);

    assert_eq!(syncobj.client.protocol_error(), None);
    assert!(!syncobj.client.has_object::<WpLinuxDrmSyncobjTimelineV1>(timeline));
    assert_eq!(syncobj.client.listed_timelines(), 0);
    assert_eq!(syncobj.client.timeline_calls(), (1, 1));
}

#[test]
fn destroying_one_timeline_keeps_the_other_on_the_list() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (first, _a) = syncobj.timeline();
    let (_second, _b) = syncobj.timeline();

    syncobj.client.send(first, DESTROY, &[]);

    assert_eq!(syncobj.client.listed_timelines(), 1);
}

#[test]
fn a_client_that_goes_away_takes_its_timelines_off_the_list() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (_timeline, _made) = syncobj.timeline();

    syncobj.client.disconnect();

    assert_eq!(syncobj.client.listed_timelines(), 0);
    assert_eq!(syncobj.client.timeline_calls(), (1, 1));
}

#[test]
fn no_timeline_is_imported_while_the_compositor_has_no_device() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    syncobj.client.close_syncobj_device();

    let _ = syncobj.timeline();

    assert_eq!(
        syncobj.client.protocol_error(),
        Some((syncobj.manager, INVALID_TIMELINE))
    );
}

#[test]
fn timelines_are_imported_again_once_the_compositor_has_a_new_device() {
    let device = gpu!();
    let new_device = gpu!();
    let mut syncobj = Syncobj::new(device);
    syncobj.client.replace_syncobj_device(new_device);

    let (timeline, _made) = syncobj.timeline();

    assert_eq!(syncobj.client.protocol_error(), None);
    assert!(syncobj.client.has_object::<WpLinuxDrmSyncobjTimelineV1>(timeline));
}

#[test]
fn a_second_syncobj_surface_for_a_surface_is_an_error() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (surface, _first) = syncobj.surface();

    syncobj.client.make(syncobj.manager, GET_SURFACE, &[], &[surface]);

    assert_eq!(
        syncobj.client.protocol_error(),
        Some((syncobj.manager, SURFACE_EXISTS))
    );
}

#[test]
fn a_surface_whose_syncobj_surface_was_destroyed_can_have_a_new_one_that_is_checked() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (surface, first) = syncobj.surface();
    syncobj.client.send(first, DESTROY, &[]);
    let second = syncobj.client.make(syncobj.manager, GET_SURFACE, &[], &[surface]);
    assert_eq!(syncobj.client.protocol_error(), None);
    let (timeline, _made) = syncobj.timeline();
    syncobj.set_acquire(second, timeline, 1);

    syncobj.commit(surface);

    assert_eq!(syncobj.client.protocol_error(), Some((second, NO_BUFFER)));
}
