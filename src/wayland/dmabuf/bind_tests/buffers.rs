// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the buffers a client makes through the objects it bound, and of the modifiers on the way

use std::os::fd::AsFd;

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};

use super::*;

#[test]
fn a_plane_with_a_modifier_that_has_a_high_part_makes_a_buffer_of_that_modifier() {
    let mut client = bound_with_a_vendor_modifier(3);
    client.messages();
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);
    let file = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, 256 * 64).unwrap();

    client.send_with_fds(PARAMS, PARAMS_ADD, &[0, 0, 256, 0x0100_0000, 1], &[file.as_fd()]);
    client.send(PARAMS, PARAMS_CREATE_IMMED, &[BUFFER, 64, 64, XRGB8888, 0]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(client.state().imported_dmabufs, 1);
    assert_eq!(
        client.state().imported_modifier,
        Some(Modifier::from(VENDOR_MODIFIER))
    );
}

#[test]
fn a_client_can_destroy_the_params_it_asked_for() {
    let mut client = bound_at(3);
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);

    client.send(PARAMS, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
}

#[test]
fn a_buffer_made_through_the_real_objects_is_imported_and_its_destruction_is_reported() {
    let mut client = bound_at(3);
    client.messages();
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);
    let file = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, 256 * 64).unwrap();
    client.send_with_fds(PARAMS, PARAMS_ADD, &[0, 0, 256, 0, 0], &[file.as_fd()]);
    client.send(PARAMS, PARAMS_CREATE_IMMED, &[BUFFER, 64, 64, ARGB8888, 0]);
    assert_eq!(client.protocol_error(), None);
    assert_eq!(client.state().imported_dmabufs, 1);
    assert_eq!(client.state().destroyed_buffers, 0);

    client.send(BUFFER, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(client.state().destroyed_buffers, 1);
}
