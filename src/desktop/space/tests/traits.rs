// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The defaults of an element and what a reference to an element passes on

use super::*;

/// An element that implements only what is required
struct Bare;

impl IsAlive for Bare {
    fn alive(&self) -> bool {
        true
    }
}

impl SpaceElement for Bare {
    fn bbox(&self) -> Rectangle<i32, Logical> {
        rect(1, 2, 3, 4)
    }

    fn is_in_input_region(&self, _point: &Point<f64, Logical>) -> bool {
        true
    }

    fn set_activate(&self, _activated: bool) {}

    fn output_enter(&self, _output: &Output, _overlap: Rectangle<i32, Logical>) {}

    fn output_leave(&self, _output: &Output) {}
}

#[test]
fn the_default_z_indexes_are_those_of_the_layers_of_the_shell() {
    assert_eq!(u8::from(RenderZindex::Background), 10);
    assert_eq!(u8::from(RenderZindex::Bottom), 20);
    assert_eq!(u8::from(RenderZindex::Shell), 30);
    assert_eq!(u8::from(RenderZindex::Top), 40);
    assert_eq!(u8::from(RenderZindex::Overlay), 60);
    assert_eq!(Option::<u8>::from(RenderZindex::Top), Some(40));
    assert_eq!(Option::<u8>::from(RenderZindex::Background), Some(10));
}

#[test]
fn an_element_that_says_nothing_else_has_its_box_for_geometry_and_the_overlay_for_z_index() {
    assert_eq!(SpaceElement::geometry(&Bare), rect(1, 2, 3, 4));
    assert_eq!(SpaceElement::z_index(&Bare), RenderZindex::Overlay as u8);
    SpaceElement::refresh(&Bare);
}

#[test]
fn a_reference_to_an_element_is_the_element() {
    let item = Item::shaped("a", rect(2, 3, 10, 10), rect(0, 0, 20, 20), 40);
    let reference = &item;
    let output = output("out");

    assert_eq!(SpaceElement::geometry(&reference), rect(2, 3, 10, 10));
    assert_eq!(SpaceElement::bbox(&reference), rect(0, 0, 20, 20));
    assert_eq!(SpaceElement::z_index(&reference), 40);
    assert!(SpaceElement::is_in_input_region(&reference, &(5.0, 5.0).into()));
    assert!(!SpaceElement::is_in_input_region(
        &reference,
        &(50.0, 50.0).into()
    ));

    SpaceElement::set_activate(&reference, true);
    SpaceElement::output_enter(&reference, &output, rect(1, 2, 3, 4));
    SpaceElement::output_leave(&reference, &output);
    SpaceElement::refresh(&reference);
    assert_eq!(
        item.calls(),
        ["activate true", "enter out 1,2 3x4", "leave out", "refresh"]
    );
}

#[test]
fn the_element_a_space_holds_is_seen_by_the_space_as_it_is() {
    let item = Item::shaped("a", rect(2, 3, 10, 10), rect(0, 0, 20, 20), 40);
    let mut space = Space::default();
    space.map_element(&item, (10, 10), false);

    assert_eq!(space.element_geometry(&&item), Some(rect(10, 10, 10, 10)));
    assert_eq!(space.element_bbox(&&item), Some(rect(8, 7, 20, 20)));
}

#[test]
fn the_places_the_space_sees_an_element_in_follow_its_z_index_and_its_box() {
    let item = Item::shaped("a", rect(2, 3, 10, 10), rect(0, 0, 20, 20), 40);
    let inner = InnerElement {
        element: item.clone(),
        location: (10, 10).into(),
        outputs: HashMap::new(),
    };
    let element = SpaceElements::Element(&inner);

    assert_eq!(element.z_index(), 40);
    assert_eq!(element.bbox(), rect(8, 7, 20, 20));
    assert_eq!(element.render_location(), (8, 7).into());
}
