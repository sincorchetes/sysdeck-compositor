// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a window with a buffer gives to render

use super::*;
use crate::{
    backend::renderer::{
        element::{AsRenderElements, Element, surface::WaylandSurfaceRenderElement},
        test::DummyRenderer,
    },
    utils::Scale,
};

fn geometries(
    elements: &[WaylandSurfaceRenderElement<DummyRenderer>],
    scale: f64,
) -> Vec<(i32, i32, i32, i32)> {
    elements
        .iter()
        .map(|element| {
            let geometry = element.geometry(Scale::from(scale));
            (geometry.loc.x, geometry.loc.y, geometry.size.w, geometry.size.h)
        })
        .collect()
}

#[test]
fn a_window_renders_its_buffer_at_the_place_it_is_asked_to_with_the_alpha_and_the_scale() {
    let mut windowed = Windowed::new();
    windowed.show(100, 60);
    let mut renderer = DummyRenderer;

    let at_one = windowed
        .window
        .render_elements::<WaylandSurfaceRenderElement<DummyRenderer>>(
            &mut renderer,
            (10, 20).into(),
            Scale::from(1.0),
            0.5,
        );
    let at_two = windowed
        .window
        .render_elements::<WaylandSurfaceRenderElement<DummyRenderer>>(
            &mut renderer,
            (10, 20).into(),
            Scale::from(2.0),
            1.0,
        );

    assert_eq!(geometries(&at_one, 1.0), [(10, 20, 100, 60)]);
    assert_eq!(at_one[0].alpha(), 0.5);
    assert_eq!(geometries(&at_two, 2.0), [(10, 20, 200, 120)]);
}

#[test]
fn a_window_without_a_buffer_renders_nothing() {
    let windowed = Windowed::new();
    let mut renderer = DummyRenderer;

    let elements =
        AsRenderElements::<DummyRenderer>::render_elements::<WaylandSurfaceRenderElement<DummyRenderer>>(
            &windowed.window,
            &mut renderer,
            (0, 0).into(),
            Scale::from(1.0),
            1.0,
        );

    assert!(elements.is_empty());
}
