// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the frame of the renderer draws, read back pixel by pixel from a texture, on the software device of EGL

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

pub(super) const OPAQUE_RED: Color32F = Color32F::new(1.0, 0.0, 0.0, 1.0);
pub(super) const OPAQUE_GREEN: Color32F = Color32F::new(0.0, 1.0, 0.0, 1.0);

pub(super) fn area(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

pub(super) fn source(x: f64, y: f64, w: f64, h: f64) -> Rectangle<f64, BufferCoord> {
    Rectangle::new((x, y).into(), (w, h).into())
}

/// The bytes `RGBA` of the pixels of a canvas of `size` pixels, after `draw` painted on it
pub(super) fn painted(
    renderer: &mut GlesRenderer,
    size: i32,
    transform: Transform,
    draw: impl FnOnce(&mut GlesFrame<'_, '_>),
) -> Vec<[u8; 4]> {
    let extent = Size::<i32, BufferCoord>::from((size, size));
    let mut target =
        Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, extent).expect("a canvas");
    {
        let mut framebuffer = renderer.bind(&mut target).unwrap();
        let mut frame = renderer
            .render(&mut framebuffer, (size, size).into(), transform)
            .unwrap();
        frame
            .clear(Color32F::TRANSPARENT, &[area(0, 0, size, size)])
            .unwrap();
        draw(&mut frame);
        let sync = frame.finish().unwrap();
        renderer.wait(&sync).unwrap();
    }
    let mapping = renderer
        .copy_texture(&target, Rectangle::from_size(extent), Fourcc::Abgr8888)
        .unwrap();
    renderer
        .map_texture(&mapping)
        .unwrap()
        .as_chunks::<4>()
        .0
        .to_vec()
}

pub(super) fn at(pixels: &[[u8; 4]], size: i32, x: i32, y: i32) -> [u8; 4] {
    pixels[(y * size + x) as usize]
}

pub(super) const RED: [u8; 4] = [255, 0, 0, 255];
pub(super) const GREEN: [u8; 4] = [0, 255, 0, 255];
pub(super) const BLUE: [u8; 4] = [0, 0, 255, 255];
pub(super) const WHITE: [u8; 4] = [255, 255, 255, 255];
pub(super) const NOTHING: [u8; 4] = [0, 0, 0, 0];

#[test]
fn a_clear_paints_the_damage_and_only_the_damage() {
    let mut renderer = test_renderer();

    let pixels = painted(&mut renderer, 8, Transform::Normal, |frame| {
        frame.clear(OPAQUE_RED, &[area(2, 3, 3, 2)]).unwrap();
    });

    for y in 0..8 {
        for x in 0..8 {
            let inside = (2..5).contains(&x) && (3..5).contains(&y);
            assert_eq!(
                at(&pixels, 8, x, y),
                if inside { RED } else { NOTHING },
                "{x},{y}"
            );
        }
    }
}

#[test]
fn a_solid_fills_its_place_and_only_where_the_damage_is() {
    let mut renderer = test_renderer();

    let pixels = painted(&mut renderer, 8, Transform::Normal, |frame| {
        // the damage is relative to the place of the element
        Frame::draw_solid(frame, area(2, 1, 4, 5), &[area(1, 1, 2, 2)], OPAQUE_GREEN).unwrap();
    });

    for y in 0..8 {
        for x in 0..8 {
            let inside = (3..5).contains(&x) && (2..4).contains(&y);
            assert_eq!(
                at(&pixels, 8, x, y),
                if inside { GREEN } else { NOTHING },
                "{x},{y}"
            );
        }
    }
}

#[test]
fn a_solid_that_is_half_transparent_lets_what_is_under_it_through() {
    let mut renderer = test_renderer();

    let pixels = painted(&mut renderer, 4, Transform::Normal, |frame| {
        frame
            .clear(WHITE.map(|c| f32::from(c) / 255.0).into(), &[area(0, 0, 4, 4)])
            .unwrap();
        Frame::draw_solid(
            frame,
            area(0, 0, 4, 4),
            &[area(0, 0, 4, 4)],
            Color32F::new(0.5, 0.0, 0.0, 0.5),
        )
        .unwrap();
    });

    let [r, g, b, a] = at(&pixels, 4, 1, 1);
    assert!(
        r >= 253 && (126..=129).contains(&g) && (126..=129).contains(&b) && a >= 253,
        "{r} {g} {b} {a}"
    );
}

#[test]
fn a_frame_says_its_size_its_transform_and_the_context_it_is_of() {
    let mut renderer = test_renderer();
    let context = renderer.context_id();
    let extent = Size::<i32, BufferCoord>::from((6, 4));
    let mut target =
        Offscreen::<GlesTexture>::create_buffer(&mut renderer, Fourcc::Abgr8888, extent).unwrap();
    let mut framebuffer = renderer.bind(&mut target).unwrap();

    let mut frame = renderer
        .render(&mut framebuffer, (6, 4).into(), Transform::_90)
        .unwrap();

    let (size, transform, id) = (frame.output_size(), frame.transformation(), frame.context_id());
    frame
        .wait(&crate::backend::renderer::sync::SyncPoint::signaled())
        .unwrap();
    drop(frame.finish().unwrap());

    // the size is the one of the output, that is the one of the target turned
    assert_eq!(size, (4, 6).into());
    assert_eq!(transform, Transform::_90);
    assert_eq!(id, context);
}
