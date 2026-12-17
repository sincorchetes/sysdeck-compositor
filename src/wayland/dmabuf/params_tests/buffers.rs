// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the buffers a client asks the params to make

use super::*;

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

/// A fourcc that the `drm-fourcc` crate lists but cannot print: formatting it for the message of the
/// error panicked, and the compositor with it
#[test]
fn a_format_that_is_a_fourcc_the_crate_cannot_print_is_a_protocol_error_and_not_a_panic() {
    const BIG_ENDIAN_FLAG: u32 = 0x8000_0000;
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create(64, 64, BIG_ENDIAN_FLAG);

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
