// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a layer with a buffer gives to render, to find and to size, with a subsurface of its own

use super::*;
use crate::backend::renderer::element::AsRenderElements;
use crate::{
    backend::renderer::{
        element::{Element, surface::WaylandSurfaceRenderElement},
        test::DummyRenderer,
    },
    desktop::space::SurfaceTree,
    utils::Scale,
};

const SET_POSITION: u16 = 1;
const SET_DESYNC: u16 = 5;
const GET_SUBSURFACE: u16 = 1;

type Elements = Vec<WaylandSurfaceRenderElement<DummyRenderer>>;

fn geometries(elements: &Elements, scale: f64) -> Vec<(i32, i32, i32, i32)> {
    elements
        .iter()
        .map(|element| {
            let geometry = element.geometry(Scale::from(scale));
            (geometry.loc.x, geometry.loc.y, geometry.size.w, geometry.size.h)
        })
        .collect()
}

/// A subsurface of the panel at (4, 4) that has the buffer of 16 by 16 pixels, in the object it is
fn with_child(shelf: &mut Shelf, panel: Panel) -> u32 {
    let subcompositor = shelf.client.objects_of("wl_subcompositor")[0];
    let child = shelf.client.new_surface();
    let subsurface = shelf
        .client
        .make(subcompositor, GET_SUBSURFACE, &[], &[child, panel.surface]);
    shelf.client.send(subsurface, SET_POSITION, &[4, 4]);
    shelf.client.send(subsurface, SET_DESYNC, &[]);
    let buffer = shelf.client.objects_of("wl_buffer")[0];
    shelf.client.send(child, SURFACE_ATTACH, &[buffer, 0, 0]);
    shelf.client.send(child, SURFACE_COMMIT, &[]);
    shelf.commit(panel);
    assert_eq!(shelf.client.protocol_error(), None);
    child
}

#[test]
fn a_layer_renders_its_buffer_at_the_place_it_is_asked_to() {
    let mut shelf = Shelf::new();
    shelf.corner();
    let mut renderer = DummyRenderer;

    let at_one = shelf.with_map(|_, layers| {
        layers[0].render_elements::<WaylandSurfaceRenderElement<DummyRenderer>>(
            &mut renderer,
            (100, 200).into(),
            Scale::from(1.0),
            0.5,
        )
    });
    let at_two = shelf.with_map(|_, layers| {
        layers[0].render_elements::<WaylandSurfaceRenderElement<DummyRenderer>>(
            &mut renderer,
            (100, 200).into(),
            Scale::from(2.0),
            1.0,
        )
    });

    assert_eq!(geometries(&at_one, 1.0), [(100, 200, 16, 16)]);
    assert_eq!(at_one[0].alpha(), 0.5);
    assert_eq!(geometries(&at_two, 2.0), [(100, 200, 32, 32)]);
}

#[test]
fn a_layer_renders_its_subsurface_above_it() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();
    with_child(&mut shelf, panel);
    let mut renderer = DummyRenderer;

    let elements = shelf.with_map(|_, layers| {
        layers[0].render_elements::<WaylandSurfaceRenderElement<DummyRenderer>>(
            &mut renderer,
            (100, 200).into(),
            Scale::from(1.0),
            1.0,
        )
    });

    assert_eq!(
        geometries(&elements, 1.0),
        [(104, 204, 16, 16), (100, 200, 16, 16)]
    );
}

#[test]
fn a_surface_tree_renders_what_its_surface_has_and_is_alive_while_it_is() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();
    let surface = shelf.client.resource::<WlSurface>(panel.surface);
    let tree = SurfaceTree::from_surface(&surface);
    let mut renderer = DummyRenderer;

    let elements = AsRenderElements::<DummyRenderer>::render_elements::<
        WaylandSurfaceRenderElement<DummyRenderer>,
    >(&tree, &mut renderer, (7, 9).into(), Scale::from(1.0), 1.0);

    assert_eq!(geometries(&elements, 1.0), [(7, 9, 16, 16)]);
    assert!(crate::utils::IsAlive::alive(&tree));
    shelf.client.disconnect();
    assert!(!crate::utils::IsAlive::alive(&tree));
}

#[test]
fn the_surface_under_a_point_is_the_subsurface_when_the_point_is_on_it() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();
    let child = with_child(&mut shelf, panel);
    let (parent, child) = (
        shelf.client.resource::<WlSurface>(panel.surface),
        shelf.client.resource::<WlSurface>(child),
    );

    let (on_child, on_parent) = shelf.with_map(|_, layers| {
        (
            layers[0].surface_under((6.0, 6.0), WindowSurfaceType::ALL),
            layers[0].surface_under((2.0, 2.0), WindowSurfaceType::ALL),
        )
    });

    assert_eq!(on_child, Some((child, (4, 4).into())));
    assert_eq!(on_parent, Some((parent, (0, 0).into())));
}

#[test]
fn the_box_of_a_layer_holds_its_subsurface() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();
    with_child(&mut shelf, panel);

    let (bbox, with_popups, geometry) = shelf.with_map(|_, layers| {
        (
            layers[0].bbox(),
            layers[0].bbox_with_popups(),
            layers[0].geometry(),
        )
    });

    assert_eq!(bbox, rect(0, 0, 20, 20));
    assert_eq!(with_popups, rect(0, 0, 20, 20));
    assert_eq!(geometry, rect(0, 0, 16, 16));
}

#[test]
fn a_subsurface_is_found_in_the_layer_only_when_the_search_goes_into_subsurfaces() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();
    let child = with_child(&mut shelf, panel);
    let child = shelf.client.resource::<WlSurface>(child);

    let (all, toplevel, subsurface_only) = shelf.with_map(|map, _| {
        (
            map.layer_for_surface(&child, WindowSurfaceType::ALL).is_some(),
            map.layer_for_surface(&child, WindowSurfaceType::TOPLEVEL)
                .is_some(),
            map.layer_for_surface(&child, WindowSurfaceType::SUBSURFACE)
                .is_some(),
        )
    });

    assert!(all);
    assert!(!toplevel);
    assert!(!subsurface_only, "the search is of the surfaces under a toplevel");
}
