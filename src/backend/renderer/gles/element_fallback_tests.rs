// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a pixel shader element draws when its damage reaches past its place, and on a device with no
//! instancing, which draws in batches of ten rectangles
//!
//! The software device of Mesa has instancing, so the renderer is made again without it.

use super::element_tests::{logical, painted, pixel_element, texture_element};
use super::software::software_renderer_without;
use super::*;
use crate::{
    backend::renderer::{
        element::{Element, Kind, RenderElement},
        gles::context_activation_tests::test_renderer,
    },
    utils::{Physical, Rectangle, Transform},
};

const RED: [u8; 4] = [255, 0, 0, 255];
const NOTHING: [u8; 4] = [0, 0, 0, 0];

/// The renderer of the device, and one that has none of the instancing
fn both() -> [GlesRenderer; 2] {
    [
        test_renderer(),
        software_renderer_without(Capability::Instancing)
            .expect("Mesa provides the software device these tests need"),
    ]
}

fn area(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

fn drawn(
    renderer: &mut GlesRenderer,
    place: Rectangle<i32, Physical>,
    damage: &[Rectangle<i32, Physical>],
) -> Vec<[u8; 4]> {
    let element = pixel_element(
        renderer,
        logical(place.loc.x, place.loc.y, place.size.w, place.size.h),
        1.0,
    );
    painted(renderer, 4, |frame| {
        RenderElement::<GlesRenderer>::draw(&element, frame, element.src(), place, damage, &[], None)
            .unwrap();
    })
}

#[test]
fn a_pixel_shader_element_cuts_its_damage_at_its_place() {
    for mut renderer in both() {
        // the damage starts inside the place and ends far beyond it
        let pixels = drawn(&mut renderer, area(1, 1, 2, 2), &[area(1, 1, 10, 10)]);

        for y in 0..4 {
            for x in 0..4 {
                let inside = x == 2 && y == 2;
                assert_eq!(
                    pixels[(y * 4 + x) as usize],
                    if inside { RED } else { NOTHING },
                    "{x},{y}"
                );
            }
        }
    }
}

#[test]
fn a_pixel_shader_element_draws_every_rectangle_of_its_damage_in_batches_of_ten_or_not() {
    for mut renderer in both() {
        for count in [1, 10, 11, 16] {
            let damage: Vec<_> = (0..count).map(|i| area(i % 4, i / 4, 1, 1)).collect();

            let pixels = drawn(&mut renderer, area(0, 0, 4, 4), &damage);

            for y in 0..4 {
                for x in 0..4 {
                    assert_eq!(
                        pixels[(y * 4 + x) as usize],
                        if y * 4 + x < count { RED } else { NOTHING },
                        "{count} rectangles, {x},{y}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_texture_shader_element_says_the_transform_and_the_kind_of_its_texture() {
    let mut renderer = test_renderer();
    let element = texture_element(&mut renderer, 1.0, Transform::_90, Kind::Cursor);

    assert_eq!(element.transform(), Transform::_90);
    assert_eq!(element.kind(), Kind::Cursor);
}
