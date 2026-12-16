// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use super::*;

#[test]
fn a_second_viewport_for_the_same_surface_is_a_protocol_error() {
    let mut fixture = Fixture::new();

    fixture.get_viewport(SECOND_VIEWPORT);

    let code = fixture.error().map(|(_, code)| code);
    assert_eq!(code, Some(VIEWPORT_EXISTS));
}

#[test]
#[ignore = "bug: viewport_exists is an error of wp_viewporter but is posted on the wl_surface"]
fn the_error_of_a_second_viewport_is_posted_on_the_viewporter() {
    let mut fixture = Fixture::new();

    fixture.get_viewport(SECOND_VIEWPORT);

    assert_eq!(fixture.error(), Some((fixture.manager, VIEWPORT_EXISTS)));
}

#[test]
fn a_viewport_can_be_asked_again_after_the_first_is_destroyed() {
    let mut fixture = Fixture::new();
    fixture.set_destination(10, 20);
    fixture.client.send(VIEWPORT, VIEWPORT_DESTROY, &[]);

    fixture.get_viewport(SECOND_VIEWPORT);

    assert_eq!(fixture.error(), None);
    assert_eq!(
        fixture.pending().dst,
        None,
        "destroying the viewport clears its state"
    );
}

#[test]
fn the_viewport_asked_again_after_a_destroy_counts_as_the_viewport_of_the_surface() {
    let mut fixture = Fixture::new();
    fixture.client.send(VIEWPORT, VIEWPORT_DESTROY, &[]);
    fixture.get_viewport(SECOND_VIEWPORT);
    assert_eq!(fixture.error(), None);

    fixture.get_viewport(THIRD_VIEWPORT);

    let code = fixture.error().map(|(_, code)| code);
    assert_eq!(code, Some(VIEWPORT_EXISTS));
}

#[test]
fn a_source_rectangle_is_kept_for_the_next_commit() {
    let mut fixture = Fixture::new();

    fixture.set_source(1.0, 2.5, 30.0, 40.0);

    assert_eq!(fixture.error(), None);
    assert_eq!(
        fixture.pending().src,
        Some(Rectangle::new((1.0, 2.5).into(), (30.0, 40.0).into()))
    );
    assert_eq!(
        fixture.current().src,
        None,
        "nothing is applied before the commit"
    );
}

#[test]
fn a_source_rectangle_of_minus_one_everywhere_unsets_it() {
    let mut fixture = Fixture::new();
    fixture.set_source(1.0, 2.0, 3.0, 4.0);

    fixture.set_source(-1.0, -1.0, -1.0, -1.0);

    assert_eq!(fixture.error(), None);
    assert_eq!(fixture.pending().src, None);
}

#[test]
fn a_source_rectangle_with_a_bad_value_is_a_protocol_error() {
    let bad = [
        (0.0, 0.0, 0.0, 1.0),
        (0.0, 0.0, 1.0, 0.0),
        (0.0, 0.0, -2.0, 1.0),
        (0.0, 0.0, 1.0, -2.0),
        (-1.0, 0.0, 1.0, 1.0),
        (0.0, -0.5, 1.0, 1.0),
        (-1.0, -1.0, -1.0, 1.0),
        (-1.0, -1.0, 1.0, -1.0),
        (-1.0, 0.0, -1.0, -1.0),
    ];
    for (x, y, w, h) in bad {
        let mut fixture = Fixture::new();

        fixture.set_source(x, y, w, h);

        let viewport_error = fixture.error().map(|(_, code)| code);
        assert_eq!(viewport_error, Some(BAD_VALUE), "{x} {y} {w} {h}");
    }
}

#[test]
fn a_destination_is_rounded_to_the_logical_size_of_the_client() {
    let mut fixture = Fixture::new();

    fixture.set_destination(300, 200);

    assert_eq!(fixture.error(), None);
    assert_eq!(fixture.pending().dst, Some((300, 200).into()));
}

#[test]
fn a_destination_of_minus_one_unsets_it() {
    let mut fixture = Fixture::new();
    fixture.set_destination(5, 6);

    fixture.set_destination(-1, -1);

    assert_eq!(fixture.error(), None);
    assert_eq!(fixture.pending().dst, None);
}

#[test]
fn a_destination_with_a_bad_value_is_a_protocol_error() {
    for (w, h) in [
        (0, 1),
        (1, 0),
        (0, 0),
        (-2, 1),
        (1, -2),
        (-1, 1),
        (1, -1),
        (i32::MIN, 5),
    ] {
        let mut fixture = Fixture::new();

        fixture.set_destination(w, h);

        let code = fixture.error().map(|(_, code)| code);
        assert_eq!(code, Some(BAD_VALUE), "{w} {h}");
    }
}

#[test]
fn a_request_after_the_surface_is_gone_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    let surface = RawClient::id_of(&fixture.surface);
    fixture.client.send(surface, SURFACE_DESTROY, &[]);

    fixture.set_destination(10, 10);

    assert_eq!(fixture.error(), Some((VIEWPORT, NO_SURFACE)));
}

#[test]
fn a_source_request_after_the_surface_is_gone_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    let surface = RawClient::id_of(&fixture.surface);
    fixture.client.send(surface, SURFACE_DESTROY, &[]);

    fixture.set_source(0.0, 0.0, 1.0, 1.0);

    assert_eq!(fixture.error(), Some((VIEWPORT, NO_SURFACE)));
}

#[test]
fn a_source_size_that_is_not_whole_needs_a_destination() {
    let mut fixture = Fixture::new();
    fixture.set_source(0.0, 0.0, 10.5, 20.0);

    fixture.commit();

    assert_eq!(fixture.error(), Some((VIEWPORT, BAD_SIZE)));
}

#[test]
fn a_source_size_that_is_not_whole_is_fine_with_a_destination() {
    let mut fixture = Fixture::new();
    fixture.set_source(0.0, 0.0, 10.5, 20.0);
    fixture.set_destination(10, 20);

    fixture.commit();

    assert_eq!(fixture.error(), None);
    assert_eq!(fixture.current().dst, Some((10, 20).into()));
}

#[test]
fn a_whole_source_size_needs_no_destination() {
    let mut fixture = Fixture::new();
    fixture.set_source(0.5, 0.5, 10.0, 20.0);

    fixture.commit();

    assert_eq!(fixture.error(), None);
    assert_eq!(fixture.current().size(), Some((10, 20).into()));
}
