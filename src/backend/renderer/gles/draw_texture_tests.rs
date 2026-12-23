// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the frame of the renderer draws of a texture, read back pixel by pixel, on the software device of EGL

use super::draw_tests::*;
use super::*;
use crate::{
    backend::renderer::{Frame, Renderer, TextureFilter, gles::context_activation_tests::test_renderer},
    utils::{Buffer as BufferCoord, Physical, Rectangle, Size, Transform},
};

/// A texture of 2 by 2 pixels: red, green on top, blue, white below
pub(super) fn quadrants(renderer: &mut GlesRenderer) -> GlesTexture {
    let bytes: Vec<u8> = [RED, GREEN, BLUE, WHITE].concat();
    renderer
        .import_memory(&bytes, Fourcc::Abgr8888, Size::from((2, 2)), false)
        .expect("a texture")
}

pub(super) fn drawn(
    renderer: &mut GlesRenderer,
    transform: Transform,
    src: Rectangle<f64, BufferCoord>,
    dst: Rectangle<i32, Physical>,
    src_transform: Transform,
    alpha: f32,
) -> Vec<[u8; 4]> {
    renderer.upscale_filter(TextureFilter::Nearest).unwrap();
    let texture = quadrants(renderer);
    painted(renderer, 4, transform, |frame| {
        // through the trait, as a compositor draws; the method of the frame itself has the same body
        Frame::render_texture_from_to(
            frame,
            &texture,
            src,
            dst,
            &[Rectangle::from_size(dst.size)],
            &[],
            src_transform,
            alpha,
        )
        .unwrap();
    })
}

#[test]
fn a_texture_is_stretched_to_its_place_with_each_pixel_where_it_belongs() {
    let mut renderer = test_renderer();

    let pixels = drawn(
        &mut renderer,
        Transform::Normal,
        source(0.0, 0.0, 2.0, 2.0),
        area(0, 0, 4, 4),
        Transform::Normal,
        1.0,
    );

    for (x, y, color) in [
        (0, 0, RED),
        (3, 0, GREEN),
        (0, 3, BLUE),
        (3, 3, WHITE),
        (1, 1, RED),
        (2, 2, WHITE),
    ] {
        assert_eq!(at(&pixels, 4, x, y), color, "{x},{y}");
    }
}

#[test]
fn a_part_of_a_texture_is_drawn_when_the_source_is_that_part() {
    let mut renderer = test_renderer();

    let pixels = drawn(
        &mut renderer,
        Transform::Normal,
        source(1.0, 0.0, 1.0, 2.0),
        area(0, 0, 2, 4),
        Transform::Normal,
        1.0,
    );

    assert_eq!(at(&pixels, 4, 0, 0), GREEN);
    assert_eq!(at(&pixels, 4, 1, 1), GREEN);
    assert_eq!(at(&pixels, 4, 0, 3), WHITE);
    assert_eq!(at(&pixels, 4, 1, 2), WHITE);
    assert_eq!(at(&pixels, 4, 2, 0), NOTHING, "outside its place");
}

#[test]
fn a_texture_is_drawn_where_the_place_is_and_nowhere_else() {
    let mut renderer = test_renderer();

    let pixels = drawn(
        &mut renderer,
        Transform::Normal,
        source(0.0, 0.0, 2.0, 2.0),
        area(2, 2, 2, 2),
        Transform::Normal,
        1.0,
    );

    assert_eq!(at(&pixels, 4, 2, 2), RED);
    assert_eq!(at(&pixels, 4, 3, 2), GREEN);
    assert_eq!(at(&pixels, 4, 2, 3), BLUE);
    assert_eq!(at(&pixels, 4, 3, 3), WHITE);
    assert_eq!(at(&pixels, 4, 1, 1), NOTHING);
    assert_eq!(at(&pixels, 4, 3, 1), NOTHING);
}

#[test]
fn a_texture_of_a_transform_of_the_buffer_is_drawn_turned_or_flipped() {
    let mut renderer = test_renderer();
    let mut corners = |transform| {
        let pixels = drawn(
            &mut renderer,
            Transform::Normal,
            source(0.0, 0.0, 2.0, 2.0),
            area(0, 0, 4, 4),
            transform,
            1.0,
        );
        [
            at(&pixels, 4, 0, 0),
            at(&pixels, 4, 3, 0),
            at(&pixels, 4, 0, 3),
            at(&pixels, 4, 3, 3),
        ]
    };

    assert_eq!(corners(Transform::Normal), [RED, GREEN, BLUE, WHITE]);
    assert_eq!(corners(Transform::Flipped), [GREEN, RED, WHITE, BLUE]);
    assert_eq!(corners(Transform::Flipped180), [BLUE, WHITE, RED, GREEN]);
    assert_eq!(corners(Transform::_180), [WHITE, BLUE, GREEN, RED]);
    assert_eq!(corners(Transform::_90), [BLUE, RED, WHITE, GREEN]);
    assert_eq!(corners(Transform::_270), [GREEN, WHITE, RED, BLUE]);
}

#[test]
fn the_alpha_of_a_texture_is_how_much_of_it_is_seen() {
    let mut renderer = test_renderer();

    let pixels = drawn(
        &mut renderer,
        Transform::Normal,
        source(0.0, 0.0, 2.0, 2.0),
        area(0, 0, 4, 4),
        Transform::Normal,
        0.5,
    );

    let [r, g, b, a] = at(&pixels, 4, 0, 0);
    assert!(
        (126..=129).contains(&r) && g == 0 && b == 0 && (126..=129).contains(&a),
        "{r} {g} {b} {a}"
    );
}

#[test]
fn what_a_frame_that_is_turned_draws_is_turned_too() {
    let mut renderer = test_renderer();

    let pixels = painted(&mut renderer, 4, Transform::_90, |frame| {
        frame.clear(OPAQUE_RED, &[area(0, 0, 2, 1)]).unwrap();
    });

    let painted_pixels: Vec<_> = (0..4)
        .flat_map(|y| (0..4).map(move |x| (x, y)))
        .filter(|&(x, y)| at(&pixels, 4, x, y) == RED)
        .collect();
    assert_eq!(painted_pixels.len(), 2);
    assert!(
        painted_pixels.iter().all(|&(x, _)| x == 0 || x == 3),
        "{painted_pixels:?}"
    );
}
