// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the frame draws when the damage reaches past the place of the element, and when the device has no
//! instancing, which is the path that draws in batches of ten rectangles
//!
//! The software device of Mesa has instancing, so the renderer is made again without it.

use super::draw_tests::*;
use super::draw_texture_tests::{drawn, quadrants};
use super::software::software_renderer_without;
use super::*;
use crate::{
    backend::renderer::{Frame, Renderer, TextureFilter, gles::context_activation_tests::test_renderer},
    utils::{Buffer as BufferCoord, Physical, Rectangle, Transform},
};

fn without_instancing() -> GlesRenderer {
    software_renderer_without(Capability::Instancing)
        .expect("Mesa provides the software device these tests need")
}

/// The renderer of the device, and one that has none of the instancing
fn both() -> [GlesRenderer; 2] {
    [test_renderer(), without_instancing()]
}

#[test]
fn a_renderer_made_without_instancing_does_not_have_it_and_the_other_has() {
    let [with, without] = both();

    assert!(with.capabilities().contains(&Capability::Instancing));
    assert!(!without.capabilities().contains(&Capability::Instancing));
}

#[test]
fn the_damage_of_a_solid_is_cut_at_the_place_of_the_solid() {
    for mut renderer in both() {
        let pixels = painted(&mut renderer, 8, Transform::Normal, |frame| {
            // the damage starts inside the place and ends far beyond it
            Frame::draw_solid(frame, area(2, 1, 4, 5), &[area(1, 1, 10, 10)], OPAQUE_RED).unwrap();
        });

        for y in 0..8 {
            for x in 0..8 {
                let inside = (3..6).contains(&x) && (2..6).contains(&y);
                assert_eq!(
                    at(&pixels, 8, x, y),
                    if inside { RED } else { NOTHING },
                    "{x},{y}"
                );
            }
        }
    }
}

/// `count` damage rectangles of one pixel, in rows of five
fn cells(count: i32) -> Vec<Rectangle<i32, Physical>> {
    (0..count).map(|i| area(i % 5, i / 5, 1, 1)).collect()
}

#[test]
fn a_solid_draws_every_rectangle_of_its_damage_in_batches_of_ten_or_not() {
    for mut renderer in both() {
        for count in [1, 9, 10, 11, 20, 21, 25] {
            let damage = cells(count);
            let pixels = painted(&mut renderer, 8, Transform::Normal, |frame| {
                Frame::draw_solid(frame, area(0, 0, 8, 8), &damage, OPAQUE_GREEN).unwrap();
            });

            for y in 0..8 {
                for x in 0..8 {
                    let drawn = x < 5 && y * 5 + x < count;
                    assert_eq!(
                        at(&pixels, 8, x, y),
                        if drawn { GREEN } else { NOTHING },
                        "{count} rectangles, {x},{y}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_texture_is_drawn_in_its_place_with_or_without_instancing() {
    for mut renderer in both() {
        let pixels = drawn(
            &mut renderer,
            Transform::Normal,
            source(0.0, 0.0, 2.0, 2.0),
            area(0, 0, 4, 4),
            Transform::_90,
            1.0,
        );

        assert_eq!(
            [
                at(&pixels, 4, 0, 0),
                at(&pixels, 4, 3, 0),
                at(&pixels, 4, 0, 3),
                at(&pixels, 4, 3, 3)
            ],
            [BLUE, RED, WHITE, GREEN]
        );
    }
}

#[test]
fn a_texture_draws_every_rectangle_of_its_damage_in_batches_of_ten_or_not() {
    for mut renderer in both() {
        renderer.upscale_filter(TextureFilter::Nearest).unwrap();
        let texture = quadrants(&mut renderer);
        for count in [1, 10, 11, 16] {
            let damage: Vec<_> = (0..count).map(|i| area(i % 4, i / 4, 1, 1)).collect();
            let pixels = painted(&mut renderer, 4, Transform::Normal, |frame| {
                Frame::render_texture_from_to(
                    frame,
                    &texture,
                    Rectangle::<f64, BufferCoord>::from_size((2.0, 2.0).into()),
                    area(0, 0, 4, 4),
                    &damage,
                    &[],
                    Transform::Normal,
                    1.0,
                )
                .unwrap();
            });

            for y in 0..4 {
                for x in 0..4 {
                    let expected = match (x / 2, y / 2) {
                        _ if y * 4 + x >= count => NOTHING,
                        (0, 0) => RED,
                        (1, 0) => GREEN,
                        (0, 1) => BLUE,
                        _ => WHITE,
                    };
                    assert_eq!(at(&pixels, 4, x, y), expected, "{count} rectangles, {x},{y}");
                }
            }
        }
    }
}
