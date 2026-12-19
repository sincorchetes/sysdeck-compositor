// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a space answers: the element under a point, the output under a point and where an element is

use super::*;

/// An element of 100 by 100 whose input region is only its top left quarter
fn limited(name: &'static str) -> Item {
    let rect = rect(0, 0, 100, 100);
    Item(Rc::new(ItemData {
        name,
        geometry: rect,
        bbox: rect,
        z: RenderZindex::Shell as u8,
        alive: RefCell::new(true),
        input: Rectangle::new((0.0, 0.0).into(), (50.0, 50.0).into()),
        log: RefCell::new(Vec::new()),
    }))
}

/// An element whose geometry starts at (2, 3) inside its box of 20 by 20
fn offset(name: &'static str) -> Item {
    Item::shaped(
        name,
        rect(2, 3, 10, 10),
        rect(0, 0, 20, 20),
        RenderZindex::Shell as u8,
    )
}

#[test]
fn the_elements_are_given_back_to_front_from_either_end() {
    let mut space = Space::default();
    for name in ["a", "b", "c"] {
        space.map_element(Item::new(name, 10, 10), (0, 0), false);
    }

    let forward: Vec<_> = space.elements().map(|item| item.0.name).collect();
    let backward: Vec<_> = space.elements().rev().map(|item| item.0.name).collect();

    assert_eq!(forward, ["a", "b", "c"]);
    assert_eq!(backward, ["c", "b", "a"]);
    assert_eq!(space.elements().len(), 3);
}

#[test]
fn the_topmost_element_under_a_point_is_given_with_where_it_is() {
    let mut space = Space::default();
    space.map_element(Item::new("under", 100, 100), (0, 0), false);
    space.map_element(Item::new("over", 100, 100), (50, 50), false);

    let at = |x, y| space.element_under((x, y)).map(|(item, at)| (item.0.name, at));

    assert_eq!(at(60.0, 60.0), Some(("over", (50, 50).into())));
    assert_eq!(at(10.0, 10.0), Some(("under", (0, 0).into())));
    assert_eq!(at(500.0, 500.0), None);
}

#[test]
fn a_point_that_is_in_the_box_but_not_in_the_input_region_goes_to_the_element_below() {
    let mut space = Space::default();
    space.map_element(Item::new("under", 200, 200), (0, 0), false);
    space.map_element(limited("over"), (0, 0), false);

    let at = |x, y| space.element_under((x, y)).map(|(item, _)| item.0.name);

    assert_eq!(at(10.0, 10.0), Some("over"));
    assert_eq!(at(80.0, 80.0), Some("under"));
}

#[test]
fn the_point_is_given_to_the_element_from_the_place_it_is_drawn_at() {
    let mut space = Space::default();
    let element = limited("a");
    space.map_element(element, (200, 100), false);

    let at = |x, y| space.element_under((x, y)).map(|(item, at)| (item.0.name, at));

    assert_eq!(at(210.0, 110.0), Some(("a", (200, 100).into())));
    assert_eq!(at(260.0, 160.0), None, "inside the box, outside the input region");
}

#[test]
fn an_element_whose_geometry_is_not_at_its_corner_is_drawn_at_its_place_less_that_corner() {
    let mut space = Space::default();
    let element = offset("a");
    space.map_element(element.clone(), (10, 10), false);

    // the box is moved by (10, 10) less (2, 3), and the render location is where its corner is
    assert_eq!(space.element_bbox(&element), Some(rect(8, 7, 20, 20)));
    assert_eq!(space.element_geometry(&element), Some(rect(10, 10, 10, 10)));
    assert_eq!(space.element_location(&element), Some((10, 10).into()));
    assert_eq!(
        space.element_under((10.0, 10.0)).map(|(_, at)| at),
        Some((8, 7).into())
    );
}

#[test]
fn an_element_that_is_not_mapped_has_no_place_box_or_geometry() {
    let space = Space::<Item>::default();
    let stranger = Item::new("x", 10, 10);

    assert_eq!(space.element_location(&stranger), None);
    assert_eq!(space.element_bbox(&stranger), None);
    assert_eq!(space.element_geometry(&stranger), None);
}

#[test]
fn the_place_box_and_geometry_of_an_element_are_those_of_that_element_and_not_another() {
    let mut space = Space::default();
    let (first, second) = (Item::new("a", 10, 10), Item::new("b", 30, 40));
    space.map_element(first.clone(), (1, 2), false);
    space.map_element(second.clone(), (3, 4), false);

    assert_eq!(space.element_location(&second), Some((3, 4).into()));
    assert_eq!(space.element_bbox(&second), Some(rect(3, 4, 30, 40)));
    assert_eq!(space.element_geometry(&second), Some(rect(3, 4, 30, 40)));
    assert_eq!(space.element_location(&first), Some((1, 2).into()));
    assert_eq!(space.element_bbox(&first), Some(rect(1, 2, 10, 10)));
}

#[test]
fn the_outputs_under_a_point_are_those_that_hold_it_the_last_mapped_first() {
    let mut space = Space::<Item>::default();
    let (first, second) = (output("first"), output("second"));
    space.map_output(&first, (0, 0));
    space.map_output(&second, (1000, 0));

    let names = |x, y| -> Vec<String> { space.output_under((x, y)).map(|o| o.name()).collect() };

    assert_eq!(names(500.0, 500.0), ["first"]);
    assert_eq!(
        names(1500.0, 500.0),
        ["second", "first"],
        "both hold it, the last mapped first"
    );
    assert_eq!(names(2500.0, 500.0), ["second"]);
    assert_eq!(names(5000.0, 5000.0), Vec::<String>::new());
}
