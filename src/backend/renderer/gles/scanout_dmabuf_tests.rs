// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The 10 bit formats of a scanout buffer, painted by the renderer and read back from the memory of the buffer
//!
//! `Xrgb2101010` and `Argb2101010` are what a plane takes: the red is in the high bits of the pixel, and the
//! blue in the low ones. What the renderer paints in them is read here from the memory of the buffer, and not
//! through the renderer, so that a red and a blue that swap places are seen.
//!
//! The buffers are made by GBM on the render nodes of the machine and drawn on by the software device. A
//! node or a device that does not take one of these steps says so and is left out: it has verified nothing.

use std::fs::OpenOptions;

use super::*;
use crate::{
    backend::{
        allocator::{
            Allocator, Fourcc, Modifier,
            dmabuf::AsDmabuf,
            gbm::{GbmAllocator, GbmBuffer, GbmBufferFlags, GbmDevice},
        },
        renderer::{Bind, Color32F, Frame, Renderer, gles::context_activation_tests::test_renderer},
    },
    utils::{Physical, Rectangle, Transform},
};

const SIZE: u32 = 4;

/// A buffer of a render node, with the allocator that made it: the driver of NVIDIA needs the device to be
/// alive to export the buffer, and a buffer whose allocator was dropped fails to export there
struct Offered {
    minor: u32,
    _allocator: GbmAllocator<std::fs::File>,
    buffer: GbmBuffer,
}

fn buffers(format: Fourcc) -> Vec<Offered> {
    (128..192)
        .filter_map(|minor| {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!("/dev/dri/renderD{minor}"))
                .ok()?;
            let mut allocator = GbmAllocator::new(
                GbmDevice::new(file).ok()?,
                GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
            );
            let buffer = allocator
                .create_buffer(SIZE, SIZE, format, &[Modifier::Linear])
                .ok()?;
            Some(Offered {
                minor,
                _allocator: allocator,
                buffer,
            })
        })
        .collect()
}

#[allow(clippy::disallowed_macros)]
fn skipped(minor: u32, why: &str) {
    eprintln!("skipping renderD{minor}: {why}");
}

/// Says how many of the buffers that the nodes gave were really checked: a test that checked none passes too,
/// and this is where it is seen
#[allow(clippy::disallowed_macros)]
fn report(format: Fourcc, verified: usize, offered: usize) {
    eprintln!("{format:?}: {verified} of {offered} buffers checked");
}

/// The pixels of `buffer`, painted with `color` by the renderer, as the `u32` that the memory of the buffer holds
fn painted(renderer: &mut GlesRenderer, offered: &Offered, color: Color32F) -> Option<Vec<u32>> {
    let Offered { minor, buffer, .. } = offered;
    let Ok(mut dmabuf) = buffer.export() else {
        skipped(*minor, "it does not export a dmabuf");
        return None;
    };
    {
        let Ok(mut framebuffer) = renderer.bind(&mut dmabuf) else {
            skipped(*minor, "the software device does not take its dmabuf as a target");
            return None;
        };
        let area = Rectangle::<i32, Physical>::from_size((SIZE as i32, SIZE as i32).into());
        let mut frame = renderer
            .render(
                &mut framebuffer,
                (SIZE as i32, SIZE as i32).into(),
                Transform::Normal,
            )
            .unwrap();
        frame.clear(color, &[area]).unwrap();
        let sync = frame.finish().unwrap();
        renderer.wait(&sync).unwrap();
    }
    let read = buffer.map(0, 0, SIZE, SIZE, |mapped| {
        let stride = mapped.stride() as usize;
        let bytes = mapped.buffer();
        (0..SIZE as usize)
            .flat_map(|y| {
                (0..SIZE as usize).map(move |x| {
                    let at = y * stride + x * 4;
                    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
                })
            })
            .collect::<Vec<_>>()
    });
    match read {
        Ok(pixels) => Some(pixels),
        Err(_) => {
            skipped(*minor, "it does not map the buffer to read it");
            None
        }
    }
}

fn unit(value: u32) -> f32 {
    value as f32 / 1023.0
}

/// `[red, green, blue, alpha or padding]` of a pixel of a 10 bit scanout format
fn channels(pixel: u32) -> [u32; 4] {
    [
        (pixel >> 20) & 0x3ff,
        (pixel >> 10) & 0x3ff,
        pixel & 0x3ff,
        pixel >> 30,
    ]
}

fn assert_within(actual: u32, expected: u32, channel: &str) {
    assert!(
        actual.abs_diff(expected) <= 1,
        "{channel}: {actual} is not {expected}"
    );
}

#[test]
fn xrgb2101010_has_the_red_in_the_high_bits_and_the_blue_in_the_low_ones() {
    let mut renderer = test_renderer();
    let color = Color32F::new(unit(900), unit(503), unit(77), 1.0);

    let mut verified = 0;
    let offered = buffers(Fourcc::Xrgb2101010);
    for buffer in &offered {
        let Some(pixels) = painted(&mut renderer, buffer, color) else {
            continue;
        };
        for pixel in pixels {
            let [r, g, b, _] = channels(pixel);
            assert_within(r, 900, "red");
            assert_within(g, 503, "green");
            assert_within(b, 77, "blue");
        }
        verified += 1;
    }
    report(Fourcc::Xrgb2101010, verified, offered.len());
}

#[test]
fn argb2101010_has_the_same_channels_and_the_alpha_in_the_top_two_bits() {
    let mut renderer = test_renderer();
    let color = Color32F::new(unit(77), unit(900), unit(503), 1.0);

    let mut verified = 0;
    let offered = buffers(Fourcc::Argb2101010);
    for buffer in &offered {
        let Some(pixels) = painted(&mut renderer, buffer, color) else {
            continue;
        };
        for pixel in pixels {
            let [r, g, b, a] = channels(pixel);
            assert_within(r, 77, "red");
            assert_within(g, 900, "green");
            assert_within(b, 503, "blue");
            assert_eq!(a, 3, "an opaque pixel has both bits of alpha");
        }
        verified += 1;
    }
    report(Fourcc::Argb2101010, verified, offered.len());
}
