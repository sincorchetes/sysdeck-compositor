// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::ffi;
use super::format::*;
use crate::backend::allocator::Fourcc;

#[test]
fn the_formats_of_a_fourcc_are_the_ones_of_its_variant_with_alpha() {
    assert_eq!(
        fourcc_to_gl_formats(Fourcc::Abgr8888),
        Some((ffi::RGBA8, ffi::RGBA, ffi::UNSIGNED_BYTE))
    );
    assert_eq!(
        fourcc_to_gl_formats(Fourcc::Xbgr8888),
        fourcc_to_gl_formats(Fourcc::Abgr8888)
    );
    assert_eq!(
        fourcc_to_gl_formats(Fourcc::Argb8888),
        Some((ffi::BGRA_EXT, ffi::BGRA_EXT, ffi::UNSIGNED_BYTE))
    );
    assert_eq!(
        fourcc_to_gl_formats(Fourcc::Abgr2101010),
        Some((ffi::RGB10_A2, ffi::RGBA, ffi::UNSIGNED_INT_2_10_10_10_REV))
    );
    assert_eq!(
        fourcc_to_gl_formats(Fourcc::Abgr16161616f),
        Some((ffi::RGBA16F, ffi::RGBA, ffi::HALF_FLOAT))
    );
}

#[test]
fn a_fourcc_with_no_format_of_gl_has_none() {
    assert_eq!(fourcc_to_gl_formats(Fourcc::Nv12), None);
    assert_eq!(fourcc_to_gl_formats(Fourcc::Rgb565), None);
}

#[test]
fn an_internal_format_is_the_fourcc_that_has_it() {
    assert_eq!(gl_internal_format_to_fourcc(ffi::RGBA), Some(Fourcc::Abgr8888));
    assert_eq!(gl_internal_format_to_fourcc(ffi::RGBA8), Some(Fourcc::Abgr8888));
    assert_eq!(
        gl_internal_format_to_fourcc(ffi::BGRA_EXT),
        Some(Fourcc::Argb8888)
    );
    assert_eq!(gl_internal_format_to_fourcc(ffi::RGB8), Some(Fourcc::Bgr888));
    assert_eq!(
        gl_internal_format_to_fourcc(ffi::RGB10_A2),
        Some(Fourcc::Abgr2101010)
    );
    assert_eq!(
        gl_internal_format_to_fourcc(ffi::RGBA16F),
        Some(Fourcc::Abgr16161616f)
    );
    assert_eq!(gl_internal_format_to_fourcc(ffi::DEPTH_COMPONENT), None);
}

#[test]
fn a_read_format_and_a_type_are_the_fourcc_that_has_them() {
    assert_eq!(
        gl_read_format_to_fourcc(ffi::RGBA, ffi::UNSIGNED_BYTE),
        Some(Fourcc::Abgr8888)
    );
    assert_eq!(
        gl_read_format_to_fourcc(ffi::BGRA_EXT, ffi::UNSIGNED_BYTE),
        Some(Fourcc::Argb8888)
    );
    assert_eq!(
        gl_read_format_to_fourcc(ffi::RGB, ffi::UNSIGNED_BYTE),
        Some(Fourcc::Bgr888)
    );
    assert_eq!(
        gl_read_format_to_fourcc(ffi::RGBA, ffi::UNSIGNED_INT_2_10_10_10_REV),
        Some(Fourcc::Abgr2101010)
    );
    assert_eq!(
        gl_read_format_to_fourcc(ffi::RGBA, ffi::HALF_FLOAT),
        Some(Fourcc::Abgr16161616f)
    );
    assert_eq!(gl_read_format_to_fourcc(ffi::RGB, ffi::HALF_FLOAT), None);
}

#[test]
fn an_internal_format_is_read_in_the_format_and_type_that_suit_it() {
    assert_eq!(
        gl_read_for_internal(ffi::RGBA),
        Some((ffi::RGBA, ffi::UNSIGNED_BYTE))
    );
    assert_eq!(
        gl_read_for_internal(ffi::RGBA8),
        Some((ffi::RGBA, ffi::UNSIGNED_BYTE))
    );
    assert_eq!(
        gl_read_for_internal(ffi::BGRA_EXT),
        Some((ffi::BGRA_EXT, ffi::UNSIGNED_BYTE))
    );
    assert_eq!(
        gl_read_for_internal(ffi::RGB8),
        Some((ffi::RGB, ffi::UNSIGNED_BYTE))
    );
    assert_eq!(
        gl_read_for_internal(ffi::RGB10_A2),
        Some((ffi::RGBA, ffi::UNSIGNED_INT_2_10_10_10_REV))
    );
    assert_eq!(
        gl_read_for_internal(ffi::RGBA16F),
        Some((ffi::RGBA, ffi::HALF_FLOAT))
    );
    assert_eq!(gl_read_for_internal(ffi::DEPTH_COMPONENT), None);
}

#[test]
fn the_bits_of_a_pixel_are_those_of_its_format_and_type() {
    assert_eq!(gl_bpp(ffi::RGB, ffi::UNSIGNED_BYTE), Some(24));
    assert_eq!(gl_bpp(ffi::RGBA, ffi::UNSIGNED_BYTE), Some(32));
    assert_eq!(gl_bpp(ffi::BGRA_EXT, ffi::UNSIGNED_BYTE), Some(32));
    assert_eq!(gl_bpp(ffi::RGBA, ffi::UNSIGNED_INT_2_10_10_10_REV), Some(32));
    assert_eq!(gl_bpp(ffi::RGBA, ffi::HALF_FLOAT), Some(64));
    assert_eq!(gl_bpp(ffi::RGB, ffi::HALF_FLOAT), None);
}
