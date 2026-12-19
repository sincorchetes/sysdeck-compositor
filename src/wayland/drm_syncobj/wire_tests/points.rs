// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The points a client sets on a surface, and what becomes of them when the object or the surface is gone

use super::*;

/// A number whose two halves are different, so that a swap or a bad shift shows
const POINT: u64 = (1 << 32) + 2;

#[test]
fn the_two_halves_of_an_acquire_point_make_one_number() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (surface, syncobj_surface) = syncobj.surface();
    let (timeline, _made) = syncobj.timeline();

    syncobj.set_acquire(syncobj_surface, timeline, POINT);

    let points = syncobj.client.surface_points(surface);
    assert_eq!(points.pending_acquire, Some(POINT));
    assert_eq!(points.pending_release, None);
}

#[test]
fn the_two_halves_of_a_release_point_make_one_number() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (surface, syncobj_surface) = syncobj.surface();
    let (timeline, _made) = syncobj.timeline();

    syncobj.set_release(syncobj_surface, timeline, POINT);

    let points = syncobj.client.surface_points(surface);
    assert_eq!(points.pending_release, Some(POINT));
    assert_eq!(points.pending_acquire, None);
}

#[test]
fn destroying_the_syncobj_surface_drops_the_pending_points_and_signals_the_release() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (surface, syncobj_surface) = syncobj.surface();
    let (timeline, made) = syncobj.timeline();
    syncobj.set_acquire(syncobj_surface, timeline, 4);
    syncobj.set_release(syncobj_surface, timeline, 5);

    syncobj.client.send(syncobj_surface, DESTROY, &[]);

    assert_eq!(syncobj.client.protocol_error(), None);
    let points = syncobj.client.surface_points(surface);
    assert_eq!((points.pending_acquire, points.pending_release), (None, None));
    assert_eq!(made.signaled(), 5);
}

#[test]
fn a_surface_whose_syncobj_surface_was_destroyed_commits_without_the_checks() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (surface, syncobj_surface) = syncobj.surface();
    let (timeline, _made) = syncobj.timeline();
    syncobj.set_acquire(syncobj_surface, timeline, 4);
    syncobj.client.send(syncobj_surface, DESTROY, &[]);

    syncobj.commit(surface);

    assert_eq!(syncobj.client.protocol_error(), None);
}

#[test]
fn a_surface_that_goes_away_signals_its_pending_release_point() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (_surface, syncobj_surface) = syncobj.surface();
    let (timeline, made) = syncobj.timeline();
    syncobj.set_acquire(syncobj_surface, timeline, 4);
    syncobj.set_release(syncobj_surface, timeline, 5);

    syncobj.client.disconnect();

    assert_eq!(made.signaled(), 5);
}

#[test]
fn a_surface_that_goes_away_after_a_commit_signals_its_current_release_point() {
    let device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (surface, syncobj_surface) = syncobj.surface();
    let (timeline, made) = syncobj.timeline();
    syncobj.set_acquire(syncobj_surface, timeline, 4);
    syncobj.set_release(syncobj_surface, timeline, 5);

    // the buffer is a shm one, so the client is told off and ends, with the points committed
    syncobj.attach_and_commit(surface);

    assert_eq!(made.signaled(), 5);
}

#[test]
fn the_timelines_keep_working_on_the_new_device_when_the_compositor_changes_it() {
    let device = gpu!();
    let new_device = gpu!();
    let mut syncobj = Syncobj::new(device);
    let (_surface, syncobj_surface) = syncobj.surface();
    let (timeline, made) = syncobj.timeline();
    syncobj.set_release(syncobj_surface, timeline, 5);

    // the old device is dropped with the state that held it: only the new one is left to signal with
    syncobj.client.use_syncobj_device(new_device);
    syncobj.client.send(syncobj_surface, DESTROY, &[]);

    assert_eq!(made.signaled(), 5);
}
