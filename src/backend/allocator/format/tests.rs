// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the format tables

use super::{_impl_formats, get_bpp, get_depth, get_opaque, get_transparent, has_alpha};

/// Tests that opaque alternatives are not the same as the variant with alpha.
#[test]
fn opaque_neq() {
    for &format in _impl_formats() {
        if let Some(opaque) = get_opaque(format) {
            assert_ne!(
                format, opaque,
                "{}'s opaque alternative is the same format",
                format
            );
        }
    }
}

/// Tests that opaque alternatives are cleanly converting back with get_transparent.
#[test]
fn opaque_inverse() {
    for &format in _impl_formats() {
        if let Some(opaque) = get_opaque(format) {
            let transparent = get_transparent(opaque);
            assert_eq!(
                Some(format),
                transparent,
                "{}'s opaque alternative {} doesn't cleanly convert back, got: {:?}",
                format,
                opaque,
                transparent
            );
        }
    }
}

/// Tests that opaque alternatives for formats do not have opaque alternatives themselves.
///
/// For example, `Argb8888` should have an opaque alternative of `Xrgb8888` and `Xrgb8888` should have no
/// opaque alternative.
#[test]
fn opaque_alternatives() {
    for &format in _impl_formats() {
        if let Some(opaque) = get_opaque(format) {
            // If a format is considered to be an opaque alternative, the format should not have an opaque
            // alternative.
            let result = get_opaque(opaque);

            assert!(
                result.is_none(),
                "Format {format} has an opaque alternative, {opaque}. However {opaque} reports an opaque alternative {opaque_opaque:?} which is incorrect",
                format = format,
                opaque = opaque,
                opaque_opaque = result,
            );
        }
    }
}

/// Tests that a format and it's opaque alternative have the same number of bits per pixel.
#[test]
fn opaque_has_same_bpp() {
    for &format in _impl_formats() {
        if let Some(opaque) = get_opaque(format) {
            let format_bpp = get_bpp(format);
            let opaque_bpp = get_bpp(opaque);

            assert_eq!(
                format_bpp,
                opaque_bpp,
                "Format {format} has a bpp of {format_bpp:?}. However the opaque alternative {opaque} has a different bpp of {opaque_bpp:?}",
                format_bpp = get_bpp(format),
                opaque = opaque,
                opaque_bpp = get_bpp(opaque),
            );
        }
    }
}

/// A format with an opaque alternative should have alpha.
///
/// The opaque alternative should not have alpha.
#[test]
fn format_with_opaque_has_alpha() {
    for &format in _impl_formats() {
        if let Some(opaque) = get_opaque(format) {
            // Since the format has an opaque alternative, verify the opaque alternative does not have alpha.
            assert!(
                has_alpha(format),
                "{} has an opaque alternative but does not state it has an alpha component",
                format
            );

            // The opaque alternative should not have alpha.
            assert!(
                !has_alpha(opaque),
                "opaque alternative to {} ({}) has an alpha channel",
                format,
                opaque
            );
        }
    }
}

// A format's depth should always be equal or small to it's bits-per-pixel
#[test]
fn format_bpp_greater_or_equal_than_depth() {
    for &format in _impl_formats() {
        assert!(
            get_depth(format) <= get_bpp(format),
            "{} has a depth higher than its bpp",
            format
        );
    }
}
