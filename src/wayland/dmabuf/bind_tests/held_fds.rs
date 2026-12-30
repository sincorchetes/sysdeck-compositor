// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the cap on the descriptors a client leaves in params it does not use

use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};

use super::*;

const PARAMS_CREATE: u16 = 2;
const PLANE_IDX: u32 = 1;

/// The memory of a plane of a 64x64 ARGB8888 buffer
fn plane_file() -> OwnedFd {
    let file = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, 256 * 64).unwrap();
    file
}

fn add_plane(client: &mut RawClient, params: u32) {
    client.send_with_fds(params, PARAMS_ADD, &[0, 0, 256, 0, 0], &[plane_file().as_fd()]);
}

fn held(client: &RawClient) -> usize {
    client.state().dmabuf.held_plane_fds.held_by(&client.client.id())
}

/// Makes `count` params from `first_id` on and leaves one plane in each
fn leave_planes_in_new_params(client: &mut RawClient, first_id: u32, count: usize) {
    for params in (first_id..).take(count) {
        client.send(DMABUF, CREATE_PARAMS, &[params]);
        add_plane(client, params);
    }
}

#[test]
fn a_client_that_leaves_more_planes_than_the_cap_in_params_is_disconnected() {
    let mut client = bound_at(3);
    leave_planes_in_new_params(&mut client, PARAMS, MAX_HELD_PLANE_FDS);
    assert_eq!(client.protocol_error(), None);
    assert_eq!(held(&client), MAX_HELD_PLANE_FDS);

    let last = PARAMS + MAX_HELD_PLANE_FDS as u32;
    leave_planes_in_new_params(&mut client, last, 1);

    assert_eq!(client.protocol_error(), Some((last, PLANE_IDX)));
}

#[test]
fn the_planes_of_a_client_that_disconnects_are_no_longer_counted() {
    let mut client = bound_at(3);
    leave_planes_in_new_params(&mut client, PARAMS, 3);
    assert_eq!(held(&client), 3);

    client.disconnect();

    assert_eq!(held(&client), 0);
}

#[test]
fn destroyed_params_give_their_planes_back() {
    let mut client = bound_at(3);
    for params in (PARAMS..).take(MAX_HELD_PLANE_FDS * 2) {
        client.send(DMABUF, CREATE_PARAMS, &[params]);
        add_plane(&mut client, params);
        client.send(params, DESTROY, &[]);
    }

    assert_eq!(client.protocol_error(), None);
    assert_eq!(held(&client), 0);
}

#[test]
fn the_planes_of_params_made_into_a_buffer_are_no_longer_counted() {
    let mut client = bound_at(3);
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);
    add_plane(&mut client, PARAMS);
    client.send(PARAMS, PARAMS_CREATE_IMMED, &[BUFFER, 64, 64, ARGB8888, 0]);
    assert_eq!(held(&client), 0, "create_immed");

    client.send(DMABUF, CREATE_PARAMS, &[BUFFER + 1]);
    add_plane(&mut client, BUFFER + 1);
    client.send(BUFFER + 1, PARAMS_CREATE, &[64, 64, ARGB8888, 0]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(held(&client), 0, "create");
}
