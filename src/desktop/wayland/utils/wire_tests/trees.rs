// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The box of a surface tree and the surface under a point of it, with a subsurface and an input region

use super::*;

const SURFACE_ATTACH: u16 = 1;
const SURFACE_SET_INPUT_REGION: u16 = 5;
const SURFACE_COMMIT: u16 = 6;
const CREATE_REGION: u16 = 1;
const REGION_ADD: u16 = 1;
const GET_SUBSURFACE: u16 = 1;
const SET_POSITION: u16 = 1;
const SET_DESYNC: u16 = 5;

/// A window of 16 by 16 pixels with a subsurface of 8 by 8 pixels at (10, 20)
fn with_a_child() -> (Windowed, WlSurface, WlSurface) {
    let (mut windowed, parent) = shown();
    let parent_id = windowed.menus.window.surface;
    let client = &mut windowed.menus.shell.client;
    let subcompositor = client.objects_of("wl_subcompositor")[0];
    let child_id = client.new_surface();
    let subsurface = client.make(subcompositor, GET_SUBSURFACE, &[], &[child_id, parent_id]);
    client.send(subsurface, SET_POSITION, &[10, 20]);
    client.send(subsurface, SET_DESYNC, &[]);
    let buffer = client.shm_buffer(8, 8);
    client.send(child_id, SURFACE_ATTACH, &[buffer, 0, 0]);
    client.send(child_id, SURFACE_COMMIT, &[]);
    client.send(parent_id, SURFACE_COMMIT, &[]);
    client.messages();
    let child = client.resource::<WlSurface>(child_id);
    (windowed, parent, child)
}

#[test]
fn the_box_of_a_tree_holds_its_subsurfaces_where_they_are() {
    let (_windowed, parent, _child) = with_a_child();

    assert_eq!(bbox_from_surface_tree(&parent, (0, 0)), rect(0, 0, 18, 28));
    assert_eq!(bbox_from_surface_tree(&parent, (5, 6)), rect(5, 6, 18, 28));
}

#[test]
fn a_subsurface_of_a_subsurface_is_at_the_sum_of_their_places() {
    let (mut windowed, parent, child) = with_a_child();
    let child_id = windowed
        .menus
        .shell
        .client
        .objects_of("wl_surface")
        .last()
        .copied()
        .unwrap();
    let client = &mut windowed.menus.shell.client;
    let subcompositor = client.objects_of("wl_subcompositor")[0];
    let grandchild_id = client.new_surface();
    let subsurface = client.make(subcompositor, GET_SUBSURFACE, &[], &[grandchild_id, child_id]);
    client.send(subsurface, SET_POSITION, &[3, 4]);
    client.send(subsurface, SET_DESYNC, &[]);
    let buffer = client.shm_buffer(4, 4);
    client.send(grandchild_id, SURFACE_ATTACH, &[buffer, 0, 0]);
    client.send(grandchild_id, SURFACE_COMMIT, &[]);
    client.send(child_id, SURFACE_COMMIT, &[]);
    client.messages();
    let grandchild = client.resource::<WlSurface>(grandchild_id);

    assert_eq!(
        under_from_surface_tree(&parent, (14.0, 25.0).into(), (0, 0), WindowSurfaceType::ALL),
        Some((grandchild, (13, 24).into()))
    );
    assert_eq!(
        under_from_surface_tree(&parent, (11.0, 21.0).into(), (0, 0), WindowSurfaceType::ALL),
        Some((child, (10, 20).into()))
    );
    assert_eq!(bbox_from_surface_tree(&parent, (0, 0)), rect(0, 0, 18, 28));
}

#[test]
fn the_box_of_a_tree_without_a_subsurface_is_the_box_of_its_surface() {
    let (_windowed, parent) = shown();

    assert_eq!(bbox_from_surface_tree(&parent, (3, 4)), rect(3, 4, 16, 16));
}

#[test]
fn the_box_of_a_surface_that_is_not_mapped_is_the_point_it_is_given() {
    let windowed = Windowed::new();

    assert_eq!(
        bbox_from_surface_tree(&windowed.surface(), (3, 4)),
        rect(3, 4, 0, 0)
    );
}

#[test]
fn the_surface_under_a_point_is_the_topmost_and_comes_with_where_it_is() {
    let (_windowed, parent, child) = with_a_child();

    assert_eq!(
        under_from_surface_tree(&parent, (12.0, 22.0).into(), (0, 0), WindowSurfaceType::ALL),
        Some((child, (10, 20).into()))
    );
    assert_eq!(
        under_from_surface_tree(&parent, (5.0, 5.0).into(), (0, 0), WindowSurfaceType::ALL),
        Some((parent.clone(), (0, 0).into()))
    );
    assert_eq!(
        under_from_surface_tree(&parent, (50.0, 50.0).into(), (0, 0), WindowSurfaceType::ALL),
        None
    );
}

#[test]
fn the_place_the_tree_is_given_moves_the_point_that_is_asked_for() {
    let (_windowed, parent, child) = with_a_child();

    assert_eq!(
        under_from_surface_tree(&parent, (112.0, 222.0).into(), (100, 200), WindowSurfaceType::ALL),
        Some((child, (110, 220).into()))
    );
    assert_eq!(
        under_from_surface_tree(&parent, (12.0, 22.0).into(), (100, 200), WindowSurfaceType::ALL),
        None
    );
}

#[test]
fn the_subsurfaces_are_looked_at_only_when_the_type_says_so() {
    let (_windowed, parent, _child) = with_a_child();

    assert_eq!(
        under_from_surface_tree(&parent, (12.0, 22.0).into(), (0, 0), WindowSurfaceType::TOPLEVEL),
        None,
        "the point is on the child and the parent does not reach it"
    );
    assert_eq!(
        under_from_surface_tree(&parent, (5.0, 5.0).into(), (0, 0), WindowSurfaceType::TOPLEVEL),
        Some((parent.clone(), (0, 0).into()))
    );
}

#[test]
fn a_point_outside_the_input_region_of_a_surface_is_not_on_it() {
    let (mut windowed, parent) = shown();
    let parent_id = windowed.menus.window.surface;
    let client = &mut windowed.menus.shell.client;
    let compositor = client.objects_of("wl_compositor")[0];
    let region = client.make(compositor, CREATE_REGION, &[], &[]);
    client.send(region, REGION_ADD, &[0, 0, 4, 4]);
    client.send(parent_id, SURFACE_SET_INPUT_REGION, &[region]);
    client.send(parent_id, SURFACE_COMMIT, &[]);
    client.messages();

    assert_eq!(
        under_from_surface_tree(&parent, (2.0, 2.0).into(), (0, 0), WindowSurfaceType::ALL),
        Some((parent.clone(), (0, 0).into()))
    );
    assert_eq!(
        under_from_surface_tree(&parent, (10.0, 10.0).into(), (0, 0), WindowSurfaceType::ALL),
        None
    );
}

#[test]
fn a_window_with_a_subsurface_has_a_box_that_holds_it() {
    let (windowed, _parent, _child) = with_a_child();
    windowed.window.on_commit();

    assert_eq!(windowed.window.bbox(), rect(0, 0, 18, 28));
}
