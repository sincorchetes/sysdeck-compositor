// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Mapping, unmapping and finding the layers of a map

use super::*;
use crate::output::{Output, PhysicalProperties, Subpixel};

fn another_output() -> Output {
    Output::new(
        "another".into(),
        PhysicalProperties {
            size: (200, 150).into(),
            subpixel: Subpixel::Unknown,
            make: "fuzz".into(),
            model: "fuzz".into(),
            serial_number: "1".into(),
        },
    )
}

#[test]
fn a_layer_is_mapped_once_and_unmapping_it_gives_back_what_it_took() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    assert_eq!(shelf.with_map(|map, _| map.len()), 1);
    assert_eq!(shelf.zone(), rect(0, 30, 1920, 1050));

    shelf.with_map(|map, layers| {
        assert!(map.map_layer(&layers[0]).is_ok());
        assert_eq!(map.len(), 1, "a layer that is mapped is not mapped twice");
        map.unmap_layer(&layers[0]);
        map.unmap_layer(&layers[0]);
    });

    assert_eq!(shelf.with_map(|map, _| map.len()), 0);
    assert_eq!(shelf.zone(), rect(0, 0, 1920, 1080));
    assert_eq!(
        shelf.with_map(|map, layers| map.layer_geometry(&layers[0])),
        None,
        "a layer that is not mapped has no geometry"
    );
}

#[test]
fn a_layer_that_is_mapped_somewhere_cannot_be_mapped_on_another_output() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    let other = another_output();

    let result = shelf.with_map(|_, layers| layer_map_for_output(&other).map_layer(&layers[0]));

    assert!(matches!(result, Err(LayerError::AlreadyMapped)));
    assert_eq!(layer_map_for_output(&other).len(), 0);
}

#[test]
fn a_map_knows_its_output_and_its_layers_by_the_layer_they_are_on() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30).on(BOTTOM_LAYER));
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 0).on(TOP_LAYER));
    shelf.panel(Ask::new(BOTTOM | LEFT | RIGHT, (0, 30), 0).on(TOP_LAYER));
    let output = shelf.client.layer_output();

    let (known, all, bottom, top, overlay) = shelf.with_map(|map, _| {
        (
            map.output(),
            map.layers().count(),
            map.layers_on(WlrLayer::Bottom).count(),
            map.layers_on(WlrLayer::Top).count(),
            map.layers_on(WlrLayer::Overlay).count(),
        )
    });

    assert_eq!(known, Some(output));
    assert_eq!((all, bottom, top, overlay), (3, 1, 2, 0));
}

#[test]
fn a_geometry_is_the_place_of_the_layer_and_the_size_of_its_buffer() {
    let mut shelf = Shelf::new();
    shelf.corner();

    let geometry = shelf.with_map(|map, layers| map.layer_geometry(&layers[0]));

    assert_eq!(geometry, Some(rect(1904, 1064, 16, 16)));
}

#[test]
fn the_layer_under_a_point_is_the_one_whose_box_has_it_on_its_layer() {
    let mut shelf = Shelf::new();
    shelf.corner();

    let (inside, outside, other_layer) = shelf.with_map(|map, _| {
        (
            map.layer_under(WlrLayer::Top, (1910.0, 1070.0)).is_some(),
            map.layer_under(WlrLayer::Top, (10.0, 10.0)).is_some(),
            map.layer_under(WlrLayer::Bottom, (1910.0, 1070.0)).is_some(),
        )
    });

    assert!(inside);
    assert!(!outside);
    assert!(!other_layer);
}

#[test]
fn a_layer_is_found_from_its_surface_and_not_from_another() {
    let mut shelf = Shelf::new();
    let first = shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    let second = shelf.panel(Ask::new(BOTTOM | LEFT | RIGHT, (0, 30), 30));
    let strangers = shelf.client.new_surface();
    let (first, second, stranger) = (
        shelf.client.resource::<WlSurface>(first.surface),
        shelf.client.resource::<WlSurface>(second.surface),
        shelf.client.resource::<WlSurface>(strangers),
    );

    let surface_of = |layer: Option<&LayerSurface>| layer.map(|layer| layer.wl_surface().clone());
    let (of_first, of_second, of_stranger, popups_only) = shelf.with_map(|map, _| {
        (
            surface_of(map.layer_for_surface(&first, WindowSurfaceType::TOPLEVEL)),
            surface_of(map.layer_for_surface(&second, WindowSurfaceType::TOPLEVEL)),
            surface_of(map.layer_for_surface(&stranger, WindowSurfaceType::TOPLEVEL)),
            surface_of(map.layer_for_surface(&first, WindowSurfaceType::POPUP)),
        )
    });

    assert_eq!(of_first, Some(first));
    assert_eq!(of_second, Some(second));
    assert!(of_stranger.is_none());
    assert!(popups_only.is_none(), "the layer itself is not one of its popups");
}

#[test]
fn a_layer_whose_client_is_gone_is_taken_out_by_the_cleanup_and_the_zone_comes_back() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    shelf.with_map(|map, _| map.cleanup());
    assert_eq!(shelf.with_map(|map, _| map.len()), 1, "a live layer stays");

    shelf.client.disconnect();
    shelf.with_map(|map, _| map.cleanup());

    assert_eq!(shelf.with_map(|map, _| map.len()), 0);
    assert_eq!(shelf.zone(), rect(0, 0, 1920, 1080));
}
