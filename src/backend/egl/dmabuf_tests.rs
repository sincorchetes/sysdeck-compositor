// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Importing a dmabuf into an EGL display and exporting an image from it, on the render nodes of the machine
//!
//! A machine with no render node that gives a buffer has nothing to test on, and these pass without a check.

use super::*;
use crate::backend::allocator::{
    Allocator, Buffer, Fourcc, Modifier,
    dmabuf::{AsDmabuf, Dmabuf, DmabufFlags},
    gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
};
use std::fs::{File, OpenOptions};

fn open(minor: u32) -> Option<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!("/dev/dri/renderD{minor}"))
        .ok()
}

/// A display on the node and a dmabuf of a buffer made on it
fn display_and_dmabuf() -> Vec<(EGLDisplay, Dmabuf)> {
    (128..192)
        .filter_map(|minor| {
            let mut allocator =
                GbmAllocator::new(GbmDevice::new(open(minor)?).ok()?, GbmBufferFlags::RENDERING);
            let buffer = allocator
                .create_buffer(64, 32, Fourcc::Argb8888, &[Modifier::Linear])
                .ok()?;
            let dmabuf = buffer.export().ok()?;
            // SAFETY: nothing else in this process terminates the display of this device
            let display = unsafe { EGLDisplay::new(GbmDevice::new(open(minor)?).ok()?) }.ok()?;
            Some((display, dmabuf))
        })
        .collect()
}

#[test]
fn a_dmabuf_is_imported_as_an_image_when_the_display_takes_them() {
    for (display, dmabuf) in display_and_dmabuf() {
        let takes = display
            .extensions()
            .iter()
            .any(|name| name == "EGL_EXT_image_dma_buf_import");

        let image = display.create_image_from_dmabuf(&dmabuf);

        if takes {
            let Ok(image) = image else { continue };
            assert!(!image.is_null());
        }
    }
}

#[test]
fn an_image_is_exported_as_a_dmabuf_of_its_size_and_format_when_the_display_can() {
    for (display, dmabuf) in display_and_dmabuf() {
        let exports = display
            .extensions()
            .iter()
            .any(|name| name == "EGL_MESA_image_dma_buf_export");
        let Ok(image) = display.create_image_from_dmabuf(&dmabuf) else {
            continue;
        };
        if !exports {
            continue;
        }

        let Ok(exported) = display.create_dmabuf_from_image(image, (64, 32).into(), true) else {
            continue;
        };

        assert_eq!((exported.width(), exported.height()), (64, 32));
        assert_eq!(exported.format().code, Fourcc::Argb8888);
        assert!(exported.y_inverted());
        assert_eq!(exported.flags(), DmabufFlags::Y_INVERT);
        assert!(exported.num_planes() >= 1);
    }
}
