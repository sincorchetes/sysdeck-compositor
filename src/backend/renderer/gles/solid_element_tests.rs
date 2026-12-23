// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A solid color element drawn on the software device of EGL

use super::element_tests::painted;
use super::*;
use crate::{
    backend::renderer::{
        Color32F,
        element::{
            Element, Kind, RenderElement,
            solid::{SolidColorBuffer, SolidColorRenderElement},
        },
        gles::context_activation_tests::test_renderer,
    },
    utils::{Physical, Rectangle, Scale},
};

#[test]
fn a_solid_color_element_paints_its_color_where_its_place_and_its_damage_are() {
    let mut renderer = test_renderer();
    let buffer = SolidColorBuffer::new((2, 2), Color32F::new(0.0, 1.0, 0.0, 1.0));
    let element = SolidColorRenderElement::from_buffer(&buffer, (1, 1), 1.0, 1.0, Kind::Unspecified);
    let place = element.geometry(Scale::from(1.0));
    assert_eq!(
        place,
        Rectangle::<i32, Physical>::new((1, 1).into(), (2, 2).into())
    );

    let pixels = painted(&mut renderer, 4, |frame| {
        RenderElement::<GlesRenderer>::draw(
            &element,
            frame,
            element.src(),
            place,
            &[Rectangle::from_size((2, 2).into())],
            &[],
            None,
        )
        .unwrap();
    });

    for y in 0..4 {
        for x in 0..4 {
            let inside = (1..3).contains(&x) && (1..3).contains(&y);
            let expected = if inside { [0, 255, 0, 255] } else { [0, 0, 0, 0] };
            assert_eq!(pixels[(y * 4 + x) as usize], expected, "{x},{y}");
        }
    }
}
