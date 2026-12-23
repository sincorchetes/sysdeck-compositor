// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The targets that carry more than 8 bits per component, painted and read back channel by channel
//!
//! The colors have a different value in each channel, and none is gray: a red and a blue that swap places,
//! or a channel that is cut to 8 bits, change what is read. A device that cannot make a target of a format
//! says so and the test goes no further: it has verified nothing for that format.
//!
//! `Abgr2101010` and `Abgr16161616f` are the formats of the renderer for these targets: the scanout formats
//! `Xrgb2101010` and `Argb2101010` of a plane are not textures of the renderer and are not tested here.

use super::*;
use crate::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Color32F, ExportMem, Frame, Offscreen, Renderer,
            gles::context_activation_tests::test_renderer,
        },
    },
    utils::{Buffer as BufferCoord, Physical, Rectangle, Size, Transform},
};

const SIZE: i32 = 2;

/// The bytes of a target of `SIZE` by `SIZE` pixels that was cleared to `color` and read back in `read_as`,
/// or `None` if the device cannot make a target of `format`
fn cleared(renderer: &mut GlesRenderer, format: Fourcc, read_as: Fourcc, color: Color32F) -> Option<Vec<u8>> {
    let size = Size::<i32, BufferCoord>::from((SIZE, SIZE));
    let Ok(mut target) = Offscreen::<GlesTexture>::create_buffer(renderer, format, size) else {
        #[allow(clippy::disallowed_macros)]
        {
            eprintln!("skipping: this device cannot make a target of {format:?}");
        }
        return None;
    };
    {
        let mut framebuffer = renderer.bind(&mut target).unwrap();
        let area = Rectangle::<i32, Physical>::from_size((SIZE, SIZE).into());
        let mut frame = renderer
            .render(&mut framebuffer, (SIZE, SIZE).into(), Transform::Normal)
            .unwrap();
        frame.clear(color, &[area]).unwrap();
        let sync = frame.finish().unwrap();
        renderer.wait(&sync).unwrap();
    }
    let mapping = renderer
        .copy_texture(&target, Rectangle::from_size(size), read_as)
        .unwrap();
    Some(renderer.map_texture(&mapping).unwrap().to_vec())
}

/// `[red, green, blue, alpha]` of the pixel `n` of a target of `Abgr2101010`
fn ten_bits(bytes: &[u8], n: usize) -> [u32; 4] {
    let at = n * 4;
    let pixel = u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    [
        pixel & 0x3ff,
        (pixel >> 10) & 0x3ff,
        (pixel >> 20) & 0x3ff,
        pixel >> 30,
    ]
}

/// A half precision float
fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * fraction * 2f32.powi(-24),
        31 => sign * f32::INFINITY,
        _ => sign * (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    }
}

fn halves(bytes: &[u8], n: usize) -> [f32; 4] {
    let at = n * 8;
    [0, 1, 2, 3].map(|c| half(u16::from_le_bytes([bytes[at + c * 2], bytes[at + c * 2 + 1]])))
}

fn unit(value: u32) -> f32 {
    value as f32 / 1023.0
}

fn assert_within(actual: u32, expected: u32, channel: &str) {
    assert!(
        actual.abs_diff(expected) <= 1,
        "{channel}: {actual} is not {expected}"
    );
}

#[test]
fn a_ten_bit_target_keeps_each_channel_in_its_place_with_all_its_bits() {
    let mut renderer = test_renderer();
    // none is a multiple of what 8 bits can say: 503 is between 501 and 505
    let color = Color32F::new(unit(900), unit(503), unit(77), 1.0);

    let Some(bytes) = cleared(&mut renderer, Fourcc::Abgr2101010, Fourcc::Abgr2101010, color) else {
        return;
    };

    assert_eq!(bytes.len(), (SIZE * SIZE * 4) as usize);
    for n in 0..(SIZE * SIZE) as usize {
        let [r, g, b, a] = ten_bits(&bytes, n);
        assert_within(r, 900, "red");
        assert_within(g, 503, "green");
        assert_within(b, 77, "blue");
        assert_eq!(a, 3, "an opaque pixel has both bits of alpha");
    }
}

#[test]
fn a_ten_bit_target_read_as_eight_bits_gives_the_nearest_byte_of_each_channel() {
    let mut renderer = test_renderer();
    let color = Color32F::new(unit(900), unit(503), unit(77), 1.0);

    let Some(bytes) = cleared(&mut renderer, Fourcc::Abgr2101010, Fourcc::Abgr8888, color) else {
        return;
    };

    // 900 / 1023 of 255 is 224.3, 503 / 1023 is 125.4 and 77 / 1023 is 19.2
    for (actual, expected) in bytes[..4].iter().zip([224u8, 125, 19, 255]) {
        assert!(
            actual.abs_diff(expected) <= 1,
            "{:?} is not [224, 125, 19, 255]",
            &bytes[..4]
        );
    }
}

#[test]
fn a_half_float_target_keeps_each_channel_in_its_place_and_what_is_over_one() {
    let mut renderer = test_renderer();
    // each of these is exact in a half float
    let color = Color32F::new(2.5, 0.3125, 0.0625, 1.0);

    let Some(bytes) = cleared(&mut renderer, Fourcc::Abgr16161616f, Fourcc::Abgr16161616f, color) else {
        return;
    };

    assert_eq!(bytes.len(), (SIZE * SIZE * 8) as usize);
    for n in 0..(SIZE * SIZE) as usize {
        assert_eq!(halves(&bytes, n), [2.5, 0.3125, 0.0625, 1.0], "pixel {n}");
    }
}

#[test]
fn the_half_float_of_a_channel_is_the_one_that_was_asked_for_and_not_its_neighbor() {
    let mut renderer = test_renderer();
    let color = Color32F::new(0.0625, 0.25, 1.75, 0.5);

    let Some(bytes) = cleared(&mut renderer, Fourcc::Abgr16161616f, Fourcc::Abgr16161616f, color) else {
        return;
    };

    assert_eq!(halves(&bytes, 0), [0.0625, 0.25, 1.75, 0.5]);
}
