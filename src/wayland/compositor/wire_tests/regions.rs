// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_region`: the rectangles a client adds and subtracts, and what is ignored

use super::*;
use crate::{
    utils::{Logical, Rectangle},
    wayland::compositor::RectangleKind,
};

const ADD: u16 = 1;
const SUBTRACT: u16 = 2;
const DESTROY: u16 = 0;

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (width, height).into())
}

#[test]
fn a_new_region_is_empty() {
    let mut wire = Wire::new();
    let region = wire.region();

    assert!(wire.region_of(region).rects.is_empty());
}

#[test]
fn added_and_subtracted_rectangles_are_kept_in_order() {
    let mut wire = Wire::new();
    let region = wire.region();

    wire.send(region, ADD, &[0, 0, 10, 10]);
    wire.send(region, SUBTRACT, &[2, 3, 4, 5]);

    let rects = wire.region_of(region).rects;
    assert_eq!(rects.len(), 2);
    assert!(matches!(rects[0].0, RectangleKind::Add));
    assert_eq!(rects[0].1, rect(0, 0, 10, 10));
    assert!(matches!(rects[1].0, RectangleKind::Subtract));
    assert_eq!(rects[1].1, rect(2, 3, 4, 5));
}

#[test]
fn rectangles_without_area_are_ignored() {
    let mut wire = Wire::new();
    let region = wire.region();

    for (width, height) in [(0, 5), (5, 0), (0, 0), (-1, 5), (5, -1), (-2, -2)] {
        wire.send(region, ADD, &[0, 0, width, height]);
        wire.send(region, SUBTRACT, &[0, 0, width, height]);
    }

    assert_eq!(wire.client.protocol_error(), None);
    assert!(wire.region_of(region).rects.is_empty());
}

#[test]
fn a_rectangle_of_one_pixel_is_kept() {
    let mut wire = Wire::new();
    let region = wire.region();

    wire.send(region, ADD, &[0, 0, 1, 1]);
    wire.send(region, SUBTRACT, &[0, 0, 1, 1]);

    assert_eq!(wire.region_of(region).rects.len(), 2);
}

#[test]
fn the_rectangles_of_a_client_with_a_scale_are_divided_by_it() {
    let mut wire = Wire::new();
    wire.client.compositor_client_state().set_client_scale(2.0);
    let region = wire.region();

    wire.send(region, ADD, &[4, 6, 8, 10]);
    wire.send(region, SUBTRACT, &[2, 2, 4, 4]);

    let rects = wire.region_of(region).rects;
    assert_eq!(rects[0].1, rect(2, 3, 4, 5));
    assert_eq!(rects[1].1, rect(1, 1, 2, 2));
}

#[test]
fn a_surface_keeps_the_region_as_it_was_when_it_was_set() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let region = wire.region();
    wire.send(region, ADD, &[0, 0, 10, 10]);
    wire.send(surface, SET_INPUT_REGION, &[region as i32]);

    wire.send(region, ADD, &[20, 20, 5, 5]);

    assert_eq!(
        wire.attributes(surface, |a| a.input_region.as_ref().map(|r| r.rects.len())),
        Some(1)
    );
    assert_eq!(wire.region_of(region).rects.len(), 2);
}

#[test]
fn a_destroyed_region_is_gone_and_the_client_stays_connected() {
    let mut wire = Wire::new();
    let region = wire.region();

    wire.send(region, DESTROY, &[]);
    wire.client.messages();

    assert!(!wire.client.has_object::<WlRegion>(region));
    assert_eq!(wire.client.protocol_error(), None);
}

#[test]
fn regions_are_copied_into_the_pending_state_and_none_clears_them() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let region = wire.region();
    wire.send(region, 1, &[0, 0, 10, 10]);

    wire.send(surface, SET_OPAQUE_REGION, &[region as i32]);
    wire.send(surface, SET_INPUT_REGION, &[region as i32]);

    assert_eq!(
        wire.attributes(surface, |a| a.opaque_region.as_ref().map(|r| r.rects.len())),
        Some(1)
    );
    assert_eq!(
        wire.attributes(surface, |a| a.input_region.as_ref().map(|r| r.rects.len())),
        Some(1)
    );

    wire.send(surface, SET_OPAQUE_REGION, &[0]);
    wire.send(surface, SET_INPUT_REGION, &[0]);
    assert!(wire.attributes(surface, |a| a.opaque_region.is_none() && a.input_region.is_none()));
}

#[test]
fn the_opaque_and_the_input_region_are_kept_apart() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let region = wire.region();
    wire.send(region, 1, &[0, 0, 10, 10]);

    wire.send(surface, SET_OPAQUE_REGION, &[region as i32]);

    assert!(wire.attributes(surface, |a| a.input_region.is_none()));
}
