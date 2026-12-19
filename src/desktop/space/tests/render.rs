// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The render elements of a space for a region, with the renderer that draws nothing

use super::*;
use crate::{
    backend::renderer::{
        element::{Element, Id, Kind, solid::SolidColorRenderElement},
        test::DummyRenderer,
        utils::CommitCounter,
    },
    utils::{Physical, Scale},
};

/// Draws as a block of its box, at the place it is asked to
impl<R: Renderer> AsRenderElements<R> for Item {
    type RenderElement = SolidColorRenderElement;

    fn render_elements<C: From<SolidColorRenderElement>>(
        &self,
        _renderer: &mut R,
        location: Point<i32, Physical>,
        scale: Scale<f64>,
        alpha: f32,
    ) -> Vec<C> {
        let size = self.0.bbox.size.to_f64().to_physical(scale).to_i32_round();
        vec![
            SolidColorRenderElement::new(
                Id::new(),
                Rectangle::new(location, size),
                CommitCounter::default(),
                Color32F::new(1.0, 0.0, 0.0, alpha),
                Kind::Unspecified,
            )
            .into(),
        ]
    }
}

fn geometries(elements: &[SolidColorRenderElement], scale: f64) -> Vec<(i32, i32, i32, i32)> {
    elements
        .iter()
        .map(|element| {
            let geometry = element.geometry(Scale::from(scale));
            (geometry.loc.x, geometry.loc.y, geometry.size.w, geometry.size.h)
        })
        .collect()
}

#[test]
fn the_elements_of_a_region_are_drawn_top_first_at_their_place_less_the_corner_of_the_region() {
    let mut space = Space::default();
    space.map_element(Item::new("under", 100, 100), (100, 200), false);
    space.map_element(Item::new("over", 50, 50), (120, 220), false);
    let mut renderer = DummyRenderer;

    let elements = space.render_elements_for_region(&mut renderer, &rect(100, 200, 300, 300), 1.0, 1.0);

    assert_eq!(geometries(&elements, 1.0), [(20, 20, 50, 50), (0, 0, 100, 100)]);
}

#[test]
fn the_elements_outside_a_region_are_not_drawn_and_the_scale_and_the_alpha_go_to_each() {
    let mut space = Space::default();
    space.map_element(Item::new("inside", 100, 100), (100, 200), false);
    space.map_element(Item::new("outside", 100, 100), (5000, 5000), false);
    let mut renderer = DummyRenderer;

    let elements = space.render_elements_for_region(&mut renderer, &rect(100, 200, 300, 300), 2.0, 0.5);

    assert_eq!(geometries(&elements, 2.0), [(0, 0, 200, 200)]);
    assert_eq!(elements[0].alpha(), 0.5);
}

#[test]
fn a_region_that_holds_no_element_draws_nothing() {
    let mut space = Space::default();
    space.map_element(Item::new("a", 10, 10), (0, 0), false);
    let mut renderer = DummyRenderer;

    let elements = space.render_elements_for_region(&mut renderer, &rect(500, 500, 10, 10), 1.0, 1.0);

    assert!(elements.is_empty());
}
