// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the dmabuf protocol

use super::*;

const MIB: u64 = 1 << 20;

fn plane(index: u32, offset: u32, stride: u32, file_size: Option<u64>) -> PlaneBounds {
    PlaneBounds {
        index,
        offset,
        stride,
        file_size,
    }
}

fn error_of(
    result: Result<(), (zwp_linux_buffer_params_v1::Error, String)>,
) -> Option<zwp_linux_buffer_params_v1::Error> {
    result.err().map(|(error, _)| error)
}

#[test]
fn a_buffer_that_fits_in_its_file_is_accepted() {
    // 64 x 64 pixels of 4 bytes
    assert!(check_bounds(64, 64, &[plane(0, 0, 256, Some(256 * 64))]).is_ok());
}

#[test]
fn a_subsampled_plane_may_be_smaller_than_its_stride_times_the_height() {
    let planes = [plane(0, 0, 256, Some(256 * 64)), plane(1, 0, 256, Some(256 * 32))];

    assert!(check_bounds(64, 64, &planes).is_ok());
}

#[test]
fn a_file_that_cannot_be_measured_is_left_to_the_importer() {
    assert!(check_bounds(64, 64, &[plane(0, 0, 256, None)]).is_ok());
}

#[test]
fn a_zero_width_or_height_is_refused_whatever_the_planes_say() {
    let planes = [plane(0, 0, 0, Some(MIB))];

    assert_eq!(
        error_of(check_bounds(0, 64, &planes)),
        Some(zwp_linux_buffer_params_v1::Error::InvalidDimensions)
    );
    assert_eq!(
        error_of(check_bounds(64, 0, &planes)),
        Some(zwp_linux_buffer_params_v1::Error::InvalidDimensions)
    );
}

#[test]
fn a_negative_height_does_not_get_through_a_zero_stride() {
    // stride 0 times a height read as `u32` is 0, so the old checks of the planes let it by
    assert_eq!(
        error_of(check_bounds(64, -1, &[plane(0, 0, 0, Some(MIB))])),
        Some(zwp_linux_buffer_params_v1::Error::InvalidDimensions)
    );
}

#[test]
fn an_offset_and_a_stride_that_would_wrap_are_refused() {
    // offset + stride overflows 32 bits; the file is just big enough for the wrapped sum
    let plane = plane(0, u32::MAX, 10, Some(u64::from(u32::MAX) + 5));

    assert_eq!(
        error_of(check_bounds(1, 1, &[plane])),
        Some(zwp_linux_buffer_params_v1::Error::OutOfBounds)
    );
}

#[test]
fn a_plane_that_ends_past_its_file_is_refused() {
    assert_eq!(
        error_of(check_bounds(64, 64, &[plane(0, 0, 256, Some(256 * 63))])),
        Some(zwp_linux_buffer_params_v1::Error::OutOfBounds)
    );
}

#[test]
fn an_offset_past_the_end_of_the_file_is_refused() {
    assert_eq!(
        error_of(check_bounds(1, 1, &[plane(0, 1000, 4, Some(100))])),
        Some(zwp_linux_buffer_params_v1::Error::OutOfBounds)
    );
}
