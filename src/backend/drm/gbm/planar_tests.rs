// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The planar views of a GBM buffer, on the render nodes of the machine
//!
//! A machine with no render node that gives a buffer has nothing to test on, and these pass without a check
//! there.

use super::planar::{BufferObjectInternal, OpaqueBufferWrapper};
use super::*;
use crate::backend::allocator::{
    Allocator, Modifier,
    gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
};
use std::fs::OpenOptions;

fn buffers() -> Vec<GbmBuffer> {
    (128..192)
        .filter_map(|minor| {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!("/dev/dri/renderD{minor}"))
                .ok()?;
            let mut allocator = GbmAllocator::new(GbmDevice::new(file).ok()?, GbmBufferFlags::RENDERING);
            allocator
                .create_buffer(64, 32, Fourcc::Argb8888, &[Modifier::Linear])
                .ok()
        })
        .collect()
}

#[test]
fn a_buffer_object_is_what_the_buffer_is_unless_the_pitches_and_offsets_are_given() {
    for bo in buffers() {
        let plain = BufferObjectInternal {
            bo: &bo,
            pitches: None,
            offsets: None,
        };
        let given = BufferObjectInternal {
            bo: &bo,
            pitches: Some([1, 2, 3, 4]),
            offsets: Some([5, 6, 7, 8]),
        };

        assert_eq!(PlanarBuffer::size(&plain), (64, 32));
        assert_eq!(PlanarBuffer::format(&plain), Fourcc::Argb8888);
        assert_eq!(PlanarBuffer::modifier(&plain), PlanarBuffer::modifier(&bo));
        assert_eq!(PlanarBuffer::pitches(&plain), PlanarBuffer::pitches(&bo));
        assert!(PlanarBuffer::pitches(&plain)[0] >= 64 * 4);
        assert_eq!(PlanarBuffer::offsets(&plain), PlanarBuffer::offsets(&bo));
        assert!(PlanarBuffer::handles(&plain)[0].is_some());
        assert_eq!(PlanarBuffer::handles(&plain), PlanarBuffer::handles(&bo));
        assert_eq!(PlanarBuffer::pitches(&given), [1, 2, 3, 4]);
        assert_eq!(PlanarBuffer::offsets(&given), [5, 6, 7, 8]);
        assert_eq!(PlanarBuffer::size(&given), (64, 32));
        assert_eq!(given.width(), 64, "it is the buffer by its deref");
    }
}

#[test]
fn an_opaque_view_of_a_buffer_has_the_format_without_alpha_and_all_the_rest_the_same() {
    for bo in buffers() {
        let opaque = OpaqueBufferWrapper(&bo);

        assert_eq!(PlanarBuffer::format(&opaque), Fourcc::Xrgb8888);
        assert_eq!(PlanarBuffer::size(&opaque), (64, 32));
        assert_eq!(PlanarBuffer::modifier(&opaque), PlanarBuffer::modifier(&bo));
        assert_eq!(PlanarBuffer::pitches(&opaque), PlanarBuffer::pitches(&bo));
        assert_eq!(PlanarBuffer::handles(&opaque), PlanarBuffer::handles(&bo));
        assert_eq!(PlanarBuffer::offsets(&opaque), PlanarBuffer::offsets(&bo));
    }
}
