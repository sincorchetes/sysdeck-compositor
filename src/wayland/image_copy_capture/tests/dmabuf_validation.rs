// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Which dmabuf buffers a capture accepts: the size and the format with its modifier

use std::os::fd::AsFd;

use rustix::fs::{MemfdFlags, ftruncate, makedev, memfd_create};
use wayland_server::protocol::wl_buffer::WlBuffer;

use crate::{
    backend::{
        allocator::{Fourcc, Modifier},
        drm::DrmNode,
    },
    utils::Size,
    wayland::{
        buffer::raw_client::RawClient,
        image_copy_capture::{
            BufferConstraints, DmabufConstraints, FailureReason,
            constraints::{validate_buffer, validate_dmabuf},
        },
    },
};

const REGISTRY: u32 = 2;
const DMABUF: u32 = 3;
const PARAMS: u32 = 4;
const BUFFER: u32 = 5;
const CREATE_PARAMS: u16 = 1;
const PARAMS_ADD: u16 = 1;
const PARAMS_CREATE_IMMED: u16 = 3;
const ARGB8888: u32 = 0x3432_5241;
const DRM_MAJOR: u32 = 226;
const RENDER_NODE_MINOR: u32 = 128;

/// A dmabuf buffer of `width` by `height` pixels in argb8888 with the linear modifier
fn a_dmabuf_buffer(width: u32, height: u32) -> (RawClient, WlBuffer) {
    let mut client = RawClient::new();
    let global = client
        .globals(REGISTRY)
        .into_iter()
        .find(|global| global.interface == "zwp_linux_dmabuf_v1")
        .unwrap();
    client.bind(REGISTRY, &global, 3, DMABUF);
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);
    let stride = width * 4;
    let file = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, u64::from(stride * height)).unwrap();
    client.send_with_fds(PARAMS, PARAMS_ADD, &[0, 0, stride, 0, 0], &[file.as_fd()]);
    client.send(PARAMS, PARAMS_CREATE_IMMED, &[BUFFER, width, height, ARGB8888, 0]);
    assert_eq!(client.protocol_error(), None);
    let buffer = client.state().imported_buffer.clone().unwrap();
    (client, buffer)
}

fn constraints(width: i32, height: i32, formats: Vec<(Fourcc, Vec<Modifier>)>) -> BufferConstraints {
    let node = DrmNode::from_dev_id(makedev(DRM_MAJOR, RENDER_NODE_MINOR).into()).unwrap();
    BufferConstraints {
        size: Size::from((width, height)),
        shm: vec![],
        dma: Some(DmabufConstraints { node, formats }),
    }
}

fn argb_linear() -> Vec<(Fourcc, Vec<Modifier>)> {
    vec![(Fourcc::Argb8888, vec![Modifier::Linear])]
}

#[test]
fn a_buffer_of_the_size_and_format_asked_for_is_valid() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);

    let result = validate_dmabuf(&buffer, &constraints(64, 48, argb_linear()));

    assert_eq!(result, Ok(()));
}

#[test]
fn a_buffer_bigger_than_asked_for_is_valid() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);

    let result = validate_dmabuf(&buffer, &constraints(32, 24, argb_linear()));

    assert_eq!(result, Ok(()));
}

#[test]
fn a_buffer_one_pixel_too_narrow_is_refused() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);

    let result = validate_dmabuf(&buffer, &constraints(65, 48, argb_linear()));

    assert_eq!(result, Err(FailureReason::BufferConstraints));
}

#[test]
fn a_buffer_one_pixel_too_short_is_refused() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);

    let result = validate_dmabuf(&buffer, &constraints(64, 49, argb_linear()));

    assert_eq!(result, Err(FailureReason::BufferConstraints));
}

#[test]
fn a_format_the_constraints_do_not_list_is_refused() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);
    let formats = vec![(Fourcc::Xrgb8888, vec![Modifier::Linear])];

    let result = validate_dmabuf(&buffer, &constraints(64, 48, formats));

    assert_eq!(result, Err(FailureReason::BufferConstraints));
}

#[test]
fn a_modifier_the_constraints_do_not_list_for_the_format_is_refused() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);
    let formats = vec![(Fourcc::Argb8888, vec![Modifier::Invalid])];

    let result = validate_dmabuf(&buffer, &constraints(64, 48, formats));

    assert_eq!(result, Err(FailureReason::BufferConstraints));
}

#[test]
fn the_modifier_of_another_format_does_not_make_a_format_valid() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);
    let formats = vec![
        (Fourcc::Argb8888, vec![Modifier::Invalid]),
        (Fourcc::Xrgb8888, vec![Modifier::Linear]),
    ];

    let result = validate_dmabuf(&buffer, &constraints(64, 48, formats));

    assert_eq!(result, Err(FailureReason::BufferConstraints));
}

#[test]
fn any_listed_format_and_modifier_pair_makes_the_buffer_valid() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);
    let formats = vec![
        (Fourcc::Xrgb8888, vec![Modifier::Linear]),
        (Fourcc::Argb8888, vec![Modifier::Invalid, Modifier::Linear]),
    ];

    let result = validate_dmabuf(&buffer, &constraints(64, 48, formats));

    assert_eq!(result, Ok(()));
}

#[test]
fn constraints_without_dmabuf_support_refuse_a_dmabuf() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);
    let mut without = constraints(64, 48, argb_linear());
    without.dma = None;

    let result = validate_dmabuf(&buffer, &without);

    assert_eq!(result, Err(FailureReason::BufferConstraints));
}

#[test]
fn the_general_check_sends_a_dmabuf_to_the_dmabuf_validation() {
    let (_client, buffer) = a_dmabuf_buffer(64, 48);

    assert_eq!(
        validate_buffer(&buffer, &constraints(64, 48, argb_linear())),
        Ok(())
    );
    assert_eq!(
        validate_buffer(&buffer, &constraints(65, 48, argb_linear())),
        Err(FailureReason::BufferConstraints)
    );
}
