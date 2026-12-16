// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the planes a client adds to the params

use super::*;

#[test]
fn a_buffer_with_one_plane_that_fits_is_handed_to_the_compositor() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), None);
    assert_eq!(fixture.client.state().imported_dmabufs, 1);
}

#[test]
fn an_immediate_buffer_is_handed_to_the_compositor_too() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.create_immed(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), None);
    assert_eq!(fixture.client.state().imported_dmabufs, 1);
}

#[test]
fn a_plane_index_past_the_last_plane_is_a_protocol_error() {
    let mut fixture = Fixture::new();

    fixture.add_plane_of_a_64_pixel_square(MAX_PLANES as u32);

    assert_eq!(fixture.error_code(), Some(PLANE_IDX));
}

#[test]
fn the_last_plane_index_is_accepted() {
    let mut fixture = Fixture::new();

    fixture.add_plane_of_a_64_pixel_square(MAX_PLANES as u32 - 1);

    assert_eq!(fixture.error_code(), None);
}

#[test]
fn the_same_plane_twice_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);

    fixture.add_plane_of_a_64_pixel_square(0);

    assert_eq!(fixture.error_code(), Some(PLANE_SET));
}

#[test]
fn planes_with_other_modifiers_are_a_protocol_error() {
    let mut fixture = Fixture::new();
    let (first, second) = (Fixture::file(1024), Fixture::file(1024));
    fixture.add(&first, 0, 0, 256, 0);

    fixture.add(&second, 1, 0, 256, 1);

    assert_eq!(fixture.error_code(), Some(INVALID_FORMAT));
}

#[test]
fn planes_with_the_same_modifier_are_fine() {
    let mut fixture = Fixture::new();
    let (first, second) = (Fixture::file(1024), Fixture::file(1024));
    fixture.add(&first, 0, 0, 256, 7);

    fixture.add(&second, 1, 0, 256, 7);

    assert_eq!(fixture.error_code(), None);
}

#[test]
fn params_cannot_make_two_buffers() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);
    fixture.create(64, 64, ARGB8888);

    fixture.create(64, 64, ARGB8888);

    assert_eq!(fixture.error_code(), Some(ALREADY_USED));
}

#[test]
fn a_plane_cannot_be_added_after_the_buffer_is_made() {
    let mut fixture = Fixture::new();
    fixture.add_plane_of_a_64_pixel_square(0);
    fixture.create(64, 64, ARGB8888);

    fixture.add_plane_of_a_64_pixel_square(1);

    assert_eq!(fixture.error_code(), Some(ALREADY_USED));
}
