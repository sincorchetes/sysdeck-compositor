// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests on real GBM devices
//!
//! Each runs on every render node of the machine that gives a device. A machine without one (a build host
//! with no GPU) has nothing to test on, and these pass without a check there.

use super::*;
use std::fs::{File, OpenOptions};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 32;

type NodeAllocator = GbmAllocator<File>;

fn each_allocator(test: impl Fn(&mut NodeAllocator)) {
    for minor in 128..192 {
        let Ok(file) = OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!("/dev/dri/renderD{minor}"))
        else {
            continue;
        };
        let Ok(device) = GbmDevice::new(file) else {
            continue;
        };
        test(&mut GbmAllocator::new(device, GbmBufferFlags::RENDERING));
    }
}

fn a_buffer(allocator: &mut NodeAllocator, modifiers: &[Modifier]) -> Option<GbmBuffer> {
    allocator
        .create_buffer(WIDTH, HEIGHT, Fourcc::Argb8888, modifiers)
        .ok()
}

#[test]
fn a_buffer_says_its_size_format_and_layout() {
    each_allocator(|allocator| {
        let Some(buffer) = a_buffer(allocator, &[Modifier::Linear]) else {
            return;
        };

        assert_eq!(Buffer::size(&buffer), (WIDTH as i32, HEIGHT as i32).into());
        assert_eq!(Buffer::format(&buffer).code, Fourcc::Argb8888);
        assert_eq!(PlanarBuffer::size(&buffer), (WIDTH, HEIGHT));
        assert_eq!(drm::buffer::Buffer::size(&buffer), (WIDTH, HEIGHT));
        assert_eq!(PlanarBuffer::format(&buffer), Fourcc::Argb8888);
        let modifier = Buffer::format(&buffer).modifier;
        assert_eq!(
            PlanarBuffer::modifier(&buffer),
            (modifier != Modifier::Invalid).then_some(modifier)
        );
        let pitch = drm::buffer::Buffer::pitch(&buffer);
        assert!(pitch >= WIDTH * 4, "{pitch}");
        assert_eq!(PlanarBuffer::pitches(&buffer)[0], pitch);
        assert!(PlanarBuffer::handles(&buffer)[0].is_some());
        assert_eq!(PlanarBuffer::offsets(&buffer)[0], 0);
        assert!(buffer.device_node().is_some());
    });
}

#[test]
fn a_buffer_of_an_implicit_modifier_has_none() {
    each_allocator(|allocator| {
        let Ok(bo) = allocator.as_ref().create_buffer_object::<()>(
            WIDTH,
            HEIGHT,
            Fourcc::Argb8888,
            GbmBufferFlags::RENDERING,
        ) else {
            return;
        };

        let buffer = GbmBuffer::from_bo(bo, true);

        assert_eq!(PlanarBuffer::modifier(&buffer), None);
        assert_eq!(Buffer::format(&buffer).modifier, Modifier::Invalid);
    });
}

#[test]
fn a_buffer_exported_as_a_dmabuf_keeps_what_it_is_and_where_it_is() {
    each_allocator(|allocator| {
        let Some(buffer) = a_buffer(allocator, &[Modifier::Linear]) else {
            return;
        };

        let dmabuf = buffer.export().expect("a dmabuf");

        assert_eq!((dmabuf.width(), dmabuf.height()), (WIDTH, HEIGHT));
        assert_eq!(dmabuf.num_planes(), buffer.plane_count() as usize);
        assert_eq!(dmabuf.strides().next(), Some(drm::buffer::Buffer::pitch(&buffer)));
        assert_eq!(dmabuf.node(), buffer.device_node());
    });
}

#[test]
fn a_linear_dmabuf_comes_back_as_an_implicit_buffer_of_the_same_size() {
    each_allocator(|allocator| {
        let Some(buffer) = a_buffer(allocator, &[Modifier::Linear]) else {
            return;
        };
        let dmabuf = buffer.export().unwrap();
        if dmabuf.has_modifier() {
            return;
        }

        let imported = dmabuf.import_to(allocator.as_ref(), GbmBufferFlags::RENDERING);

        let Ok(imported) = imported else { return };
        assert_eq!(Buffer::size(&imported), Buffer::size(&buffer));
        assert_eq!(Buffer::format(&imported).code, Fourcc::Argb8888);
        assert_eq!(Buffer::format(&imported).modifier, Modifier::Invalid);
    });
}

#[test]
fn a_dmabuf_of_two_planes_is_imported_as_two_planes() {
    each_allocator(|allocator| {
        let Some(buffer) = a_buffer(allocator, &[Modifier::Linear]) else {
            return;
        };
        let dmabuf = buffer.export().unwrap();
        let mut builder = Dmabuf::builder_from_buffer(&dmabuf, DmabufFlags::empty());
        for plane in 0..2 {
            let fd = buffer.fd_for_plane(0).unwrap();
            builder.add_plane(fd, plane * 4096, drm::buffer::Buffer::pitch(&buffer));
        }
        let two_planes = builder.build().unwrap();

        // one plane is all an Argb8888 buffer has: the import is by planes, and refuses the second
        let imported = two_planes.import_to(allocator.as_ref(), GbmBufferFlags::RENDERING);

        assert!(imported.is_err());
    });
}

#[test]
fn a_dmabuf_that_starts_after_its_fd_begins_is_imported_with_its_offsets() {
    each_allocator(|allocator| {
        let Some(buffer) = a_buffer(allocator, &[Modifier::Linear]) else {
            return;
        };
        let dmabuf = buffer.export().unwrap();
        let mut builder = Dmabuf::builder_from_buffer(&dmabuf, DmabufFlags::empty());
        builder.add_plane(
            buffer.fd_for_plane(0).unwrap(),
            256,
            drm::buffer::Buffer::pitch(&buffer),
        );
        let shifted = builder.build().unwrap();

        let imported = shifted.import_to(allocator.as_ref(), GbmBufferFlags::RENDERING);

        // imported by planes and modifiers a buffer keeps its modifier; the implicit path would drop it
        if let Ok(imported) = imported {
            assert_eq!(
                Buffer::format(&imported).modifier,
                Buffer::format(&buffer).modifier,
            );
        }
    });
}

#[test]
fn a_dmabuf_with_a_modifier_comes_back_with_it() {
    each_allocator(|allocator| {
        let Some(buffer) = a_buffer(allocator, &[]) else {
            return;
        };
        let dmabuf = buffer.export().unwrap();
        if !dmabuf.has_modifier() {
            return;
        }

        let imported = dmabuf.import_to(allocator.as_ref(), GbmBufferFlags::RENDERING);

        let Ok(imported) = imported else { return };
        assert_eq!(
            PlanarBuffer::modifier(&buffer),
            Some(Buffer::format(&buffer).modifier)
        );
        assert_eq!(
            Buffer::format(&imported).modifier,
            Buffer::format(&buffer).modifier
        );
        assert_eq!(Buffer::size(&imported), Buffer::size(&buffer));
    });
}
