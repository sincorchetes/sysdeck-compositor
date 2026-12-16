// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the DRM compositor

use super::*;

#[test]
fn drm_compositor_is_send() {
    use std::marker::PhantomData;

    use crate::backend::drm::DrmDeviceFd;

    fn is_send<T: Send>() {
        let _ = PhantomData::<T>;
    }

    is_send::<DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>>(
    );
}

#[cfg(test)]
mod cursor_copy_tests {
    use super::copy_cursor_rows;

    /// A cursor buffer of 64x64 pixels, as the plane usually has: 256 bytes a row.
    const PLANE_STRIDE: usize = 256;
    const PLANE_LEN: usize = PLANE_STRIDE * 64;

    /// An image of which every byte tells its row and column.
    fn image(stride: usize, rows: usize) -> Vec<u8> {
        (0..stride * rows)
            .map(|i| ((i / stride) as u8).wrapping_mul(31).wrapping_add(i as u8) | 1)
            .collect()
    }

    #[test]
    fn copies_a_cursor_row_by_row() {
        let src = image(16, 4);
        let mut dst = vec![0xAA; 4 * PLANE_STRIDE];

        assert!(copy_cursor_rows(&src, 16, &mut dst, PLANE_STRIDE, 4, 4));

        for row in 0..4 {
            assert_eq!(
                dst[row * PLANE_STRIDE..row * PLANE_STRIDE + 16],
                src[row * 16..row * 16 + 16]
            );
            let padding = &dst[row * PLANE_STRIDE + 16..(row + 1) * PLANE_STRIDE];
            assert!(padding.iter().all(|b| *b == 0));
        }
    }

    /// A 24x24 cursor whose rows are padded to 16 KiB is a valid `wl_shm` buffer: it used to slice
    /// the mapping out of range and panic.
    #[test]
    fn a_wide_stride_copies_only_the_pixels() {
        let src = image(16384, 24);
        let mut dst = vec![0xAA; PLANE_LEN];

        assert!(copy_cursor_rows(&src, 16384, &mut dst, PLANE_STRIDE, 24, 24));

        for row in 0..24 {
            let d = row * PLANE_STRIDE;
            assert_eq!(dst[d..d + 96], src[row * 16384..row * 16384 + 96]);
            assert!(dst[d + 96..d + PLANE_STRIDE].iter().all(|b| *b == 0));
        }
        assert!(dst[24 * PLANE_STRIDE..].iter().all(|b| *b == 0));
    }

    /// A 64x1000 buffer cropped to 64x32: the stride is the one of the plane, and the whole buffer
    /// used to be written into it.
    #[test]
    fn a_crop_of_a_tall_buffer_copies_only_the_cropped_rows() {
        let src = image(PLANE_STRIDE, 1000);
        let mut dst = vec![0xAA; PLANE_LEN];

        let copied = copy_cursor_rows(&src, PLANE_STRIDE, &mut dst, PLANE_STRIDE, 64, 32);

        assert!(copied);
        assert_eq!(dst[..32 * PLANE_STRIDE], src[..32 * PLANE_STRIDE]);
        assert!(dst[32 * PLANE_STRIDE..].iter().all(|b| *b == 0));
    }

    #[test]
    fn a_stride_shorter_than_a_row_is_refused() {
        let src = image(64, 4);
        let mut dst = vec![0; PLANE_LEN];

        assert!(!copy_cursor_rows(&src, 64, &mut dst, PLANE_STRIDE, 24, 4));
    }

    #[test]
    fn a_source_that_is_too_short_is_refused() {
        let src = image(96, 3);
        let mut dst = vec![0; PLANE_LEN];

        assert!(!copy_cursor_rows(&src, 96, &mut dst, PLANE_STRIDE, 24, 4));
    }

    #[test]
    fn a_destination_that_is_too_small_is_refused() {
        let src = image(96, 4);
        let mut dst = vec![0; PLANE_STRIDE + 50];

        assert!(!copy_cursor_rows(&src, 96, &mut dst, PLANE_STRIDE, 24, 4));
    }

    #[test]
    fn empty_and_huge_sizes_are_refused() {
        let src = image(96, 4);
        let mut dst = vec![0; PLANE_LEN];

        assert!(!copy_cursor_rows(&src, 96, &mut dst, PLANE_STRIDE, 0, 4));
        assert!(!copy_cursor_rows(&src, 96, &mut dst, PLANE_STRIDE, 24, 0));
        assert!(!copy_cursor_rows(&src, 96, &mut dst, PLANE_STRIDE, usize::MAX, 4));
        let huge = usize::MAX;
        assert!(!copy_cursor_rows(&src, huge, &mut dst, PLANE_STRIDE, 24, huge));
    }
}

#[cfg(test)]
mod plane_bit_tests {
    use super::plane_bit;

    #[test]
    fn the_first_32_planes_have_their_own_bit() {
        assert_eq!(plane_bit(0), 1);
        assert_eq!(plane_bit(31), 1 << 31);
    }

    #[test]
    fn a_plane_past_the_32nd_has_no_bit_and_does_not_panic() {
        assert_eq!(plane_bit(32), 0);
        assert_eq!(plane_bit(usize::MAX), 0);
    }
}
