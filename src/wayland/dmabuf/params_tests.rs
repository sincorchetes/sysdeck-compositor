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

#[test]
fn a_buffer_with_one_plane_that_fits_is_handed_to_the_compositor() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), None);
    assert_eq!(fixture.client.state().imported_dmabufs, 1);
}

#[test]
fn an_immediate_buffer_is_handed_to_the_compositor_too() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create_immed(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), None);
    assert_eq!(fixture.client.state().imported_dmabufs, 1);
}

#[test]
fn a_plane_index_past_the_last_plane_is_a_protocol_error() {
    let mut fixture = Fixture::new();

    fixture.add_plane_of_a_64_pixel_square(MAX_PLANES as u32);

    assert_eq!(fixture.error_code(), Some(PLANE_IDX));
}

#[test]
fn the_last_plane_index_is_accepted() {
    let mut fixture = Fixture::new();

    fixture.add_plane_of_a_64_pixel_square(MAX_PLANES as u32 - 1);

    assert_eq!(fixture.error_code(), None);
}

#[test]
fn the_same_plane_twice_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.add_plane_of_a_64_pixel_square(0);

    assert_eq!(fixture.error_code(), Some(PLANE_SET));
}

#[test]
fn planes_with_other_modifiers_are_a_protocol_error() {
    let mut fixture = Fixture::new();
    let (first, second) = (Fixture::file(1024), Fixture::file(1024));
    fixture.add(&first, 0, 0, 256, 0);

    fixture.add(&second, 1, 0, 256, 1);

    assert_eq!(fixture.error_code(), Some(INVALID_FORMAT));
}

#[test]
fn planes_with_the_same_modifier_are_fine() {
    let mut fixture = Fixture::new();
    let (first, second) = (Fixture::file(1024), Fixture::file(1024));
    fixture.add(&first, 0, 0, 256, 7);

    fixture.add(&second, 1, 0, 256, 7);

    assert_eq!(fixture.error_code(), None);
}

#[test]
fn params_cannot_make_two_buffers() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);
    fixture.create(64, 64, ARGB8888);

    fixture.create(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), Some(ALREADY_USED));
}

#[test]
fn a_plane_cannot_be_added_after_the_buffer_is_made() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);
    fixture.create(64, 64, ARGB8888);

    fixture.add_plane_of_a_64_pixel_square(1);

    assert_eq!(fixture.error_code(), Some(ALREADY_USED));
}

#[test]
fn a_buffer_without_planes_is_a_protocol_error() {
    let mut fixture = Fixture::new();

    fixture.create(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), Some(INCOMPLETE));
    assert_eq!(fixture.client.state().imported_dmabufs, 0);
}

#[test]
fn planes_that_do_not_start_at_zero_are_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(1);

    fixture.create(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), Some(INCOMPLETE));
}

#[test]
fn planes_with_a_hole_are_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);
    fixture.add_plane_of_a_64_pixel_square(2);

    fixture.create(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), Some(INCOMPLETE));
}

#[test]
fn a_format_that_is_not_a_fourcc_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create(64, 64, 0);

    assert_eq!(fixture.error_code(), Some(INVALID_FORMAT));
}

#[test]
fn a_format_the_global_does_not_offer_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create(64, 64, XRGB8888);

    assert_eq!(fixture.error_code(), Some(INVALID_FORMAT));
}

#[test]
fn a_size_that_is_not_positive_is_a_protocol_error() {
    for (width, height) in [(0, 64), (64, 0), (-1, 64), (64, -1), (i32::MIN, i32::MIN)] {
        let mut fixture = Fixture::new();
        fixture.add_plane_of_a_64_pixel_square(0);

        fixture.create(width, height, ARGB8888);

        assert_eq!(fixture.error_code(), Some(INVALID_DIMENSIONS), "{width}x{height}");
    }
}

#[test]
fn a_plane_bigger_than_its_file_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create(64, 65, ARGB8888);

    assert_eq!(fixture.error_code(), Some(OUT_OF_BOUNDS));
}

#[test]
fn a_stride_and_a_height_that_overflow_are_a_protocol_error() {
    let mut fixture = Fixture::new();
    let fd = Fixture::file(4096);
    fixture.add(&fd, 0, 0, u32::MAX, 0);

    fixture.create(1, i32::MAX, ARGB8888);

    assert_eq!(fixture.error_code(), Some(OUT_OF_BOUNDS));
}

#[test]
fn a_sampling_device_of_the_wrong_size_is_a_protocol_error() {
    let mut fixture = Fixture::new();

    // 4 bytes, one word of data
    fixture.client.send(fixture.params, SET_SAMPLING_DEVICE, &[4, 1]);

    assert_eq!(fixture.error_code(), Some(INVALID_DEV_T_SIZE));
}

#[test]
fn a_sampling_device_of_the_size_of_a_dev_t_is_accepted() {
    let mut fixture = Fixture::new();
    let size = std::mem::size_of::<libc::dev_t>() as u32;

    fixture
        .client
        .send(fixture.params, SET_SAMPLING_DEVICE, &[size, 1, 2]);

    assert_eq!(fixture.error_code(), None);
}

fn plane(index: u32, offset: u32, stride: u32, file_size: Option<u64>) -> PlaneBounds {
    PlaneBounds {
        index,
        offset,
        stride,
        file_size,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_buffer_is_made_or_ends_the_client_with_an_error_in_the_params(
        width in any::<i32>(),
        height in any::<i32>(),
        format in prop_oneof![Just(ARGB8888), any::<u32>()],
        offset in any::<u32>(),
        stride in any::<u32>(),
        file_size in 0u64..65536,
        plane_index in 0u32..8,
    ) {
        let mut fixture = Fixture::new();
        let fd = Fixture::file(file_size);
        fixture.add(&fd, plane_index, offset, stride, 0);

        fixture.create(width, height, format);

        let error = fixture.client.protocol_error();
        let imported = fixture.client.state().imported_dmabufs;
        match error {
            Some((object, _)) => {
                prop_assert_eq!(object, fixture.params);
                prop_assert_eq!(imported, 0);
            }
            None => prop_assert_eq!(imported, 1),
        }
    }

    #[test]
    fn the_bounds_of_any_plane_are_checked_without_a_panic_and_accepted_ones_fit(
        width in any::<i32>(),
        height in any::<i32>(),
        index in 0u32..8,
        offset in any::<u32>(),
        stride in any::<u32>(),
        file_size in proptest::option::of(any::<u64>()),
    ) {
        let result = check_bounds(width, height, &[plane(index, offset, stride, file_size)]);

        if result.is_ok() {
            prop_assert!(width >= 1 && height >= 1);
            let end = u64::from(stride) * height as u64 + u64::from(offset);
            prop_assert!(end <= u64::from(u32::MAX));
            if let Some(size) = file_size {
                prop_assert!(u64::from(offset) + u64::from(stride) <= size);
                if index == 0 {
                    prop_assert!(end <= size);
                }
            }
        }
    }
}
