// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The render elements of a space for an output, with the renderer that draws nothing

use super::*;
use crate::{
    backend::renderer::{
        element::{
            Element,
            solid::SolidColorRenderElement,
            utils::{
                ConstrainAlign, ConstrainScaleBehavior, CropRenderElement, RelocateRenderElement,
                RescaleRenderElement,
            },
        },
        test::DummyRenderer,
    },
    desktop::space::{
        ConstrainBehavior, ConstrainReference, OutputError, constrain_space_element, space_render_elements,
    },
    utils::Scale,
};

type Constrained = CropRenderElement<RelocateRenderElement<RescaleRenderElement<SolidColorRenderElement>>>;

fn places<E: Element>(elements: &[E], scale: f64) -> Vec<(i32, i32, i32, i32)> {
    elements
        .iter()
        .map(|element| {
            let geometry = element.geometry(Scale::from(scale));
            (geometry.loc.x, geometry.loc.y, geometry.size.w, geometry.size.h)
        })
        .collect()
}

#[test]
fn an_output_the_space_does_not_map_has_nothing_to_render() {
    let space: Space<Item> = Space::default();
    let mut renderer = DummyRenderer;

    let result = space.render_elements_for_output(&mut renderer, &output("not-mapped"), 1.0);

    assert!(matches!(result, Err(OutputError::Unmapped)));
}

#[test]
fn the_elements_on_an_output_are_drawn_at_their_place_less_the_place_of_the_output() {
    let mut space = Space::default();
    let output = output("HDMI-1");
    space.map_output(&output, (1000, 500));
    space.map_element(Item::new("seen", 100, 100), (1050, 530), false);
    space.map_element(Item::new("off", 100, 100), (10, 10), false);
    let mut renderer = DummyRenderer;

    let elements = space
        .render_elements_for_output(&mut renderer, &output, 0.5)
        .expect("a mapped output");

    assert_eq!(places(&elements, 1.0), [(50, 30, 100, 100)]);
    assert_eq!(elements[0].alpha(), 0.5);
}

#[test]
fn the_scale_of_the_output_goes_to_the_elements() {
    let mut space = Space::default();
    let output = output("HDMI-1");
    output.change_current_state(None, None, Some(crate::output::Scale::Integer(2)), None);
    space.map_output(&output, (0, 0));
    space.map_element(Item::new("seen", 100, 100), (10, 20), false);
    let mut renderer = DummyRenderer;

    let elements = space
        .render_elements_for_output(&mut renderer, &output, 1.0)
        .expect("a mapped output");

    assert_eq!(places(&elements, 2.0), [(20, 40, 200, 200)]);
}

#[test]
fn the_elements_on_the_output_are_stacked_with_the_highest_first() {
    let mut space = Space::default();
    let output = output("HDMI-1");
    space.map_output(&output, (0, 0));
    space.map_element(Item::new("under", 10, 10), (0, 0), false);
    space.map_element(Item::new("over", 20, 20), (5, 5), false);
    let mut renderer = DummyRenderer;

    let elements = space
        .render_elements_for_output(&mut renderer, &output, 1.0)
        .expect("a mapped output");

    assert_eq!(places(&elements, 1.0), [(5, 5, 20, 20), (0, 0, 10, 10)]);
}

#[test]
fn the_spaces_of_an_output_are_rendered_in_order() {
    let mut first = Space::default();
    let mut second = Space::default();
    let output = output("HDMI-1");
    first.map_output(&output, (0, 0));
    second.map_output(&output, (0, 0));
    first.map_element(Item::new("a", 10, 10), (1, 1), false);
    second.map_element(Item::new("b", 20, 20), (2, 2), false);
    let mut renderer = DummyRenderer;

    let elements = space_render_elements(&mut renderer, [&first, &second], &output, 1.0).expect("elements");

    assert_eq!(places(&elements, 1.0), [(1, 1, 10, 10), (2, 2, 20, 20)]);
    let none = space_render_elements(&mut renderer, [&Space::<Item>::default()], &output, 1.0).unwrap();
    assert!(none.is_empty());
}

#[test]
fn an_element_constrained_is_cut_where_its_box_is_not_where_the_space_put_it() {
    let item = Item::shaped(
        "a",
        rect(0, 0, 80, 40),
        rect(10, 20, 100, 50),
        RenderZindex::Shell as u8,
    );
    let mut renderer = DummyRenderer;
    let behavior = |reference| ConstrainBehavior {
        reference,
        behavior: ConstrainScaleBehavior::CutOff,
        align: ConstrainAlign::TOP_LEFT,
    };

    let by_box: Vec<Constrained> = constrain_space_element(
        &mut renderer,
        &item,
        (200, 300),
        1.0,
        1.0,
        rect(200, 300, 60, 30),
        behavior(ConstrainReference::BoundingBox),
    )
    .collect();

    // the box of the element is put at the place it was given, and cut to what is asked
    assert_eq!(by_box.len(), 1);
    let geometry = by_box[0].geometry(Scale::from(1.0));
    assert_eq!((geometry.loc.x, geometry.loc.y), (200, 300));
    assert_eq!((geometry.size.w, geometry.size.h), (60, 30));
}
