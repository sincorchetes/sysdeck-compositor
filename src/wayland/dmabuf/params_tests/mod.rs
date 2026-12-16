// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of what a client sends to `zwp_linux_buffer_params_v1`, written on the wire by a fake client

use std::os::fd::{AsFd, OwnedFd};

use proptest::prelude::*;
use rustix::fs::{MemfdFlags, ftruncate, memfd_create};

use crate::backend::allocator::dmabuf::MAX_PLANES;

use super::*;
use crate::wayland::buffer::raw_client::{RawClient, RawState};

const ADD: u16 = 1;
const CREATE: u16 = 2;
const CREATE_IMMED: u16 = 3;
const SET_SAMPLING_DEVICE: u16 = 4;

const ALREADY_USED: u32 = 0;
const PLANE_IDX: u32 = 1;
const PLANE_SET: u32 = 2;
const INCOMPLETE: u32 = 3;
const INVALID_FORMAT: u32 = 4;
const INVALID_DIMENSIONS: u32 = 5;
const OUT_OF_BOUNDS: u32 = 6;
const INVALID_DEV_T_SIZE: u32 = 8;

const ARGB8888: u32 = 0x3432_5241;
const XRGB8888: u32 = 0x3432_5258;

/// The id the client picked for its `wl_buffer`
const BUFFER: u32 = 2;

struct Fixture {
    client: RawClient,
    params: u32,
}

impl Fixture {
    fn new() -> Self {
        let client = RawClient::new();
        let formats = IndexMap::from([(Fourcc::Argb8888, IndexSet::from([Modifier::Linear]))]);
        let data = DmabufParamsData {
            id: client.state().dmabuf_global.id,
            used: AtomicBool::new(false),
            formats: Arc::new(formats),
            modifier: Mutex::new(None),
            planes: Mutex::new(Vec::new()),
            node: Mutex::new(None),
        };
        let params = client
            .client
            .create_resource::<zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, DmabufParamsData, RawState>(
                &client.handle(),
                6,
                data,
            )
            .unwrap();
        Self {
            params: RawClient::id_of(&params),
            client,
        }
    }

    /// A file of `size` bytes to stand for the memory of a plane
    fn file(size: u64) -> OwnedFd {
        let fd = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
        ftruncate(&fd, size).unwrap();
        fd
    }

    fn add(&mut self, fd: &OwnedFd, plane: u32, offset: u32, stride: u32, modifier: u64) {
        let words = [plane, offset, stride, (modifier >> 32) as u32, modifier as u32];
        self.client.send_with_fds(self.params, ADD, &words, &[fd.as_fd()]);
    }

    fn add_plane_of_a_64_pixel_square(&mut self, plane: u32) {
        let fd = Self::file(256 * 64);
        self.add(&fd, plane, 0, 256, 0);
    }

    fn create(&mut self, width: i32, height: i32, format: u32) {
        self.client
            .send(self.params, CREATE, &[width as u32, height as u32, format, 0]);
    }

    fn create_immed(&mut self, width: i32, height: i32, format: u32) {
        let words = [BUFFER, width as u32, height as u32, format, 0];
        self.client.send(self.params, CREATE_IMMED, &words);
    }

    fn error_code(&mut self) -> Option<u32> {
        self.client.protocol_error().map(|(object, code)| {
            assert_eq!(object, self.params, "the error is posted on the params");
            code
        })
    }
}

mod buffers;
mod planes;
mod props;
