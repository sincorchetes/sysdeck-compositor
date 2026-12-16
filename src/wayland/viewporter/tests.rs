// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the requests of `wp_viewporter` and `wp_viewport`, written on the wire by a fake client

use proptest::prelude::*;
use wayland_server::{Display, protocol::wl_surface::WlSurface};

use super::*;
use crate::wayland::buffer::raw_client::{RawClient, RawState, fixed};

const GET_VIEWPORT: u16 = 1;
const SET_SOURCE: u16 = 1;
const SET_DESTINATION: u16 = 2;
const SURFACE_DESTROY: u16 = 0;
const SURFACE_COMMIT: u16 = 6;
const VIEWPORT_DESTROY: u16 = 0;

const VIEWPORT_EXISTS: u32 = 0;
const BAD_VALUE: u32 = 0;
const BAD_SIZE: u32 = 1;
const OUT_OF_BUFFER: u32 = 2;
const NO_SURFACE: u32 = 3;

/// The ids the client picked for its objects
const VIEWPORT: u32 = 2;
const SECOND_VIEWPORT: u32 = 3;

struct Fixture {
    client: RawClient,
    surface: WlSurface,
    manager: u32,
}

impl Fixture {
    fn without_viewport() -> Self {
        let client = RawClient::new();
        let surface = client.surface();
        let manager = client
            .client
            .create_resource::<wp_viewporter::WpViewporter, GlobalData, RawState>(
                &client.handle(),
                1,
                GlobalData,
            )
            .unwrap();
        Self {
            manager: RawClient::id_of(&manager),
            client,
            surface,
        }
    }

    /// A client with a surface and the viewport it asked for
    fn new() -> Self {
        let mut fixture = Self::without_viewport();
        fixture.get_viewport(VIEWPORT);
        assert_eq!(fixture.error(), None);
        fixture
    }

    fn get_viewport(&mut self, id: u32) {
        let surface = RawClient::id_of(&self.surface);
        self.client.send(self.manager, GET_VIEWPORT, &[id, surface]);
    }

    fn pending(&self) -> ViewportCachedState {
        with_states(&self.surface, |states| {
            *states.cached_state.get::<ViewportCachedState>().pending()
        })
    }

    fn current(&self) -> ViewportCachedState {
        with_states(&self.surface, |states| {
            *states.cached_state.get::<ViewportCachedState>().current()
        })
    }

    fn set_source(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let words = [fixed(x), fixed(y), fixed(w), fixed(h)];
        self.client.send(VIEWPORT, SET_SOURCE, &words);
    }

    fn set_destination(&mut self, w: i32, h: i32) {
        self.client.send(VIEWPORT, SET_DESTINATION, &[w as u32, h as u32]);
    }

    fn commit(&mut self) {
        let surface = RawClient::id_of(&self.surface);
        self.client.send(surface, SURFACE_COMMIT, &[]);
    }

    fn error(&mut self) -> Option<(u32, u32)> {
        self.client.protocol_error()
    }
}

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

#[test]
fn a_surface_without_viewport_is_always_valid() {
    let fixture = Fixture::without_viewport();

    let valid = with_states(&fixture.surface, |states| {
        ensure_viewport_valid(states, (10, 10).into())
    });

    assert!(valid);
}

#[test]
fn a_source_inside_the_buffer_is_valid() {
    let mut fixture = Fixture::new();
    fixture.set_source(2.0, 2.0, 8.0, 8.0);
    fixture.commit();

    let valid = with_states(&fixture.surface, |states| {
        ensure_viewport_valid(states, (10, 10).into())
    });

    assert!(valid);
    assert_eq!(fixture.error(), None);
}

#[test]
fn a_source_outside_the_buffer_is_a_protocol_error() {
    for (x, y, w, h) in [
        (2.0, 0.0, 9.0, 10.0),
        (0.0, 2.0, 10.0, 9.0),
        (0.0, 0.0, 11.0, 10.0),
    ] {
        let mut fixture = Fixture::new();
        fixture.set_source(x, y, w, h);
        fixture.set_destination(10, 10);
        fixture.commit();

        let valid = with_states(&fixture.surface, |states| {
            ensure_viewport_valid(states, (10, 10).into())
        });

        assert!(!valid, "{x} {y} {w} {h}");
        assert_eq!(fixture.error(), Some((VIEWPORT, OUT_OF_BUFFER)));
    }
}

#[test]
fn the_size_of_a_viewport_is_the_destination_or_the_whole_part_of_the_source() {
    let both = ViewportCachedState {
        src: Some(Rectangle::new((0.0, 0.0).into(), (10.9, 20.9).into())),
        dst: Some((3, 4).into()),
    };
    let source_only = ViewportCachedState { dst: None, ..both };
    let destination_only = ViewportCachedState { src: None, ..both };

    assert_eq!(both.size(), Some((3, 4).into()));
    assert_eq!(source_only.size(), Some((10, 20).into()));
    assert_eq!(destination_only.size(), Some((3, 4).into()));
    assert_eq!(ViewportCachedState::default().size(), None);
}

#[test]
fn a_commit_of_the_cached_state_keeps_both_values_and_merges_over_the_old() {
    let dh = Display::<RawState>::new().unwrap().handle();
    let mut newer = ViewportCachedState {
        src: Some(Rectangle::new((1.0, 1.0).into(), (2.0, 2.0).into())),
        dst: Some((5, 5).into()),
    };
    let committed = newer.commit(&dh);
    let mut older = ViewportCachedState::default();

    committed.merge_into(&mut older, &dh);

    assert_eq!(older.src, newer.src);
    assert_eq!(older.dst, newer.dst);
    newer.src = None;
    let mut keeps_nothing = ViewportCachedState {
        src: Some(Rectangle::new((1.0, 1.0).into(), (2.0, 2.0).into())),
        dst: Some((5, 5).into()),
    };
    newer.merge_into(&mut keeps_nothing, &dh);
    assert_eq!(keeps_nothing.src, None, "an unset source replaces the old one");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_source_rectangle_is_kept_or_refused_by_the_rules_of_the_protocol(words in prop::array::uniform4(any::<u32>())) {
        let mut fixture = Fixture::new();

        fixture.client.send(VIEWPORT, SET_SOURCE, &words);

        let [x, y, w, h] = words.map(|word| word as i32 as f64 / 256.0);
        let unset = [x, y, w, h] == [-1.0; 4];
        let valid = x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0;
        let error = fixture.error();
        if unset || valid {
            prop_assert_eq!(error, None);
        } else {
            prop_assert_eq!(error, Some((VIEWPORT, BAD_VALUE)));
        }
    }

    #[test]
    fn any_destination_is_kept_or_refused_by_the_rules_of_the_protocol(w in any::<i32>(), h in any::<i32>()) {
        let mut fixture = Fixture::new();

        fixture.set_destination(w, h);

        let error = fixture.error();
        if (w == -1 && h == -1) || (w > 0 && h > 0) {
            prop_assert_eq!(error, None);
        } else {
            prop_assert_eq!(error, Some((VIEWPORT, BAD_VALUE)));
        }
    }

    #[test]
    fn the_size_of_a_viewport_is_the_destination_when_there_is_one(
        w in 0.0f64..1e12,
        h in 0.0f64..1e12,
        dst in proptest::option::of((1..i32::MAX, 1..i32::MAX)),
    ) {
        let state = ViewportCachedState {
            src: Some(Rectangle::new((0.0, 0.0).into(), (w, h).into())),
            dst: dst.map(Size::from),
        };

        let size = state.size();

        prop_assert_eq!(size.is_some(), true);
        if let Some(dst) = dst {
            prop_assert_eq!(size, Some(dst.into()));
        }
    }
}
