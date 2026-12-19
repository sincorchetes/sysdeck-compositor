// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The outputs a space maps, their geometry and which elements are on which

use super::*;
use crate::output::Scale as OutputScale;

#[test]
fn an_output_is_mapped_once_at_the_place_it_was_last_given() {
    let mut space = Space::<Item>::default();
    let output = output("out");

    space.map_output(&output, (100, 50));
    space.map_output(&output, (200, 60));

    assert_eq!(space.outputs().count(), 1);
    assert_eq!(space.output_geometry(&output), Some(rect(200, 60, 1920, 1080)));
}

#[test]
fn an_output_is_unmapped_and_one_that_was_not_mapped_is_left_alone() {
    let mut space = Space::<Item>::default();
    let (first, second) = (output("first"), output("second"));
    space.map_output(&first, (0, 0));
    space.map_output(&second, (1920, 0));

    space.unmap_output(&first);
    space.unmap_output(&first);
    space.unmap_output(&output("stranger"));

    assert_eq!(space.outputs().cloned().collect::<Vec<_>>(), vec![second.clone()]);
    assert_eq!(space.output_geometry(&first), None);
    assert_eq!(space.output_geometry(&second), Some(rect(1920, 0, 1920, 1080)));
}

#[test]
fn the_place_of_an_output_is_forgotten_when_it_is_unmapped() {
    let mut space = Space::<Item>::default();
    let output = output("out");
    space.map_output(&output, (100, 50));
    space.unmap_output(&output);

    space.map_output(&output, (0, 0));

    assert_eq!(space.output_geometry(&output), Some(rect(0, 0, 1920, 1080)));
}

#[test]
fn the_places_of_an_output_in_two_spaces_are_apart() {
    let (mut first, mut second) = (Space::<Item>::default(), Space::<Item>::default());
    let output = output("out");

    first.map_output(&output, (10, 20));
    second.map_output(&output, (30, 40));

    assert_eq!(first.output_geometry(&output).unwrap().loc, (10, 20).into());
    assert_eq!(second.output_geometry(&output).unwrap().loc, (30, 40).into());
}

#[test]
fn the_geometry_of_an_output_is_its_mode_in_logical_pixels_with_its_scale_and_its_transform() {
    let mut space = Space::<Item>::default();
    let output = output("out");
    space.map_output(&output, (0, 0));

    output.change_current_state(None, None, Some(OutputScale::Integer(2)), None);
    assert_eq!(space.output_geometry(&output), Some(rect(0, 0, 960, 540)));

    output.change_current_state(None, Some(Transform::_90), Some(OutputScale::Integer(1)), None);
    assert_eq!(space.output_geometry(&output), Some(rect(0, 0, 1080, 1920)));

    output.change_current_state(
        None,
        Some(Transform::Normal),
        Some(OutputScale::Fractional(1.7)),
        None,
    );
    assert_eq!(space.output_geometry(&output), Some(rect(0, 0, 1130, 636)));
}

#[test]
fn an_output_without_a_mode_has_no_geometry() {
    let mut space = Space::<Item>::default();
    let output = Output::new(
        "bare".into(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "test".into(),
            model: "test".into(),
            serial_number: "0".into(),
        },
    );
    space.map_output(&output, (0, 0));

    assert_eq!(space.output_geometry(&output), None);
}

#[test]
fn an_element_on_an_output_is_told_where_it_overlaps_it_from_its_own_corner() {
    let mut space = Space::default();
    let item = Item::new("a", 100, 100);
    space.map_element(item.clone(), (1900, 1060), false);
    item.calls();
    let output = output("out");
    space.map_output(&output, (0, 0));

    space.refresh();

    // the box starts at (1900, 1060) and the output ends at (1920, 1080): 20 by 20 of it overlaps
    assert_eq!(item.calls(), ["enter out 0,0 20x20", "refresh"]);
    assert_eq!(space.outputs_for_element(&item), vec![output]);
}

#[test]
fn an_element_on_an_output_that_starts_before_its_box_is_told_the_overlap_from_the_corner_of_the_box() {
    let mut space = Space::default();
    let item = Item::new("a", 100, 100);
    space.map_element(item.clone(), (1000, 500), false);
    let output = output("out");
    space.map_output(&output, (1050, 550));
    item.calls();

    space.refresh();

    assert_eq!(item.calls(), ["enter out 50,50 50x50", "refresh"]);
}

#[test]
fn an_element_is_told_again_only_when_its_overlap_changes() {
    let mut space = Space::default();
    let item = Item::new("a", 100, 100);
    space.map_element(item.clone(), (0, 0), false);
    let output = output("out");
    space.map_output(&output, (0, 0));
    space.refresh();
    item.calls();

    space.refresh();
    assert_eq!(item.calls(), ["refresh"], "nothing changed");

    space.map_output(&output, (50, 0));
    space.refresh();
    assert_eq!(item.calls(), ["enter out 50,0 50x100", "refresh"]);
}

#[test]
fn an_element_that_moves_off_an_output_is_told_it_left() {
    let mut space = Space::default();
    let item = Item::new("a", 100, 100);
    space.map_element(item.clone(), (0, 0), false);
    let output = output("out");
    space.map_output(&output, (0, 0));
    space.refresh();
    item.calls();

    space.relocate_element(&item, (5000, 0));
    space.refresh();

    assert_eq!(item.calls(), ["leave out", "refresh"]);
    assert!(space.outputs_for_element(&item).is_empty());
}

#[test]
fn an_element_is_told_it_left_an_output_that_was_unmapped() {
    let mut space = Space::default();
    let item = Item::new("a", 100, 100);
    space.map_element(item.clone(), (0, 0), false);
    let (first, second) = (output("first"), output("second"));
    space.map_output(&first, (0, 0));
    space.map_output(&second, (0, 0));
    space.refresh();
    item.calls();

    space.unmap_output(&first);
    space.refresh();

    assert_eq!(item.calls(), ["leave first", "refresh"]);
    assert_eq!(space.outputs_for_element(&item), vec![second]);
}

#[test]
fn an_element_that_is_dead_is_forgotten_by_the_refresh() {
    let mut space = Space::default();
    let (alive, dead) = (Item::new("alive", 10, 10), Item::new("dead", 10, 10));
    space.map_element(alive, (0, 0), false);
    space.map_element(dead.clone(), (0, 0), false);

    dead.kill();
    space.refresh();

    assert_eq!(order(&space), ["alive"]);
}

#[test]
fn the_elements_of_an_output_are_those_that_overlap_it_back_to_front() {
    let mut space = Space::default();
    let (near, far, also_near) = (
        Item::new("near", 100, 100),
        Item::new("far", 100, 100),
        Item::new("also", 100, 100),
    );
    space.map_element(near, (0, 0), false);
    space.map_element(far, (9000, 0), false);
    space.map_element(also_near, (50, 50), false);
    let output = output("out");
    space.map_output(&output, (0, 0));
    space.refresh();

    let on: Vec<_> = space
        .elements_for_output(&output)
        .map(|item| item.0.name)
        .collect();

    assert_eq!(on, ["near", "also"]);
}

#[test]
fn an_element_that_is_not_mapped_is_on_no_output() {
    let mut space = Space::default();
    let item = Item::new("a", 100, 100);
    space.map_element(item.clone(), (0, 0), false);
    let output = output("out");
    space.map_output(&output, (0, 0));
    space.refresh();

    assert!(space.outputs_for_element(&Item::new("x", 100, 100)).is_empty());
    assert_eq!(space.outputs_for_element(&item).len(), 1);
}
