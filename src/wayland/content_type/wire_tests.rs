// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_content_type_manager_v1` through a fake client

use wayland_protocols::wp::content_type::v1::server::wp_content_type_v1::Type;

use super::ContentTypeSurfaceCachedState;
use crate::wayland::{compositor::with_states, fuzz::client::FuzzClient};

const GET_SURFACE_CONTENT_TYPE: u16 = 1;
const DESTROY: u16 = 0;
const SET_CONTENT_TYPE: u16 = 1;
const SURFACE_DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const ALREADY_CONSTRUCTED: u32 = 0;
const PHOTO: u32 = 1;
const VIDEO: u32 = 2;
const GAME: u32 = 3;

struct Labeling {
    client: FuzzClient,
    manager: u32,
    surface: u32,
    label: u32,
}

impl Labeling {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("wp_content_type_manager_v1")[0];
        let surface = client.new_surface();
        let label = client.make(manager, GET_SURFACE_CONTENT_TYPE, &[], &[surface]);
        client.messages();
        Self {
            client,
            manager,
            surface,
            label,
        }
    }

    fn state(&mut self, current: bool) -> Type {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            let mut guard = states.cached_state.get::<ContentTypeSurfaceCachedState>();
            *if current { guard.current() } else { guard.pending() }.content_type()
        })
    }

    fn set(&mut self, content_type: u32) {
        self.client.send(self.label, SET_CONTENT_TYPE, &[content_type]);
    }
}

#[test]
fn a_surface_has_no_content_type_until_the_client_sets_one() {
    let mut labeling = Labeling::new();
    assert!(labeling.client.protocol_error().is_none());
    assert_eq!(labeling.state(false), Type::None);
    assert_eq!(labeling.state(true), Type::None);
}

#[test]
fn the_content_type_waits_for_the_commit() {
    let mut labeling = Labeling::new();
    labeling.set(VIDEO);
    assert_eq!(labeling.state(false), Type::Video);
    assert_eq!(labeling.state(true), Type::None);

    labeling.client.send(labeling.surface, COMMIT, &[]);
    assert_eq!(labeling.state(true), Type::Video);
    assert!(labeling.client.protocol_error().is_none());
}

#[test]
fn every_content_type_of_the_protocol_is_kept() {
    let mut labeling = Labeling::new();
    for (value, expected) in [
        (PHOTO, Type::Photo),
        (VIDEO, Type::Video),
        (GAME, Type::Game),
        (0, Type::None),
    ] {
        labeling.set(value);
        assert_eq!(labeling.state(false), expected);
    }
    assert!(labeling.client.protocol_error().is_none());
}

#[test]
fn a_content_type_the_protocol_does_not_know_is_ignored() {
    let mut labeling = Labeling::new();
    labeling.set(GAME);
    labeling.set(99);
    assert_eq!(labeling.state(false), Type::Game);
    assert!(labeling.client.protocol_error().is_none());
}

#[test]
fn a_second_content_type_for_the_same_surface_is_an_error_of_the_manager() {
    let mut labeling = Labeling::new();
    labeling.client.make(
        labeling.manager,
        GET_SURFACE_CONTENT_TYPE,
        &[],
        &[labeling.surface],
    );
    assert_eq!(
        labeling.client.protocol_error(),
        Some((labeling.manager, ALREADY_CONSTRUCTED))
    );
}

#[test]
fn a_new_content_type_is_allowed_after_the_first_is_destroyed() {
    let mut labeling = Labeling::new();
    labeling.client.send(labeling.label, DESTROY, &[]);
    labeling.client.make(
        labeling.manager,
        GET_SURFACE_CONTENT_TYPE,
        &[],
        &[labeling.surface],
    );
    assert!(labeling.client.protocol_error().is_none());
}

#[test]
fn destroying_the_object_goes_back_to_no_content_type_at_the_next_commit() {
    let mut labeling = Labeling::new();
    labeling.set(PHOTO);
    labeling.client.send(labeling.surface, COMMIT, &[]);
    labeling.client.send(labeling.label, DESTROY, &[]);
    assert_eq!(labeling.state(false), Type::None);
    assert_eq!(labeling.state(true), Type::Photo);

    labeling.client.send(labeling.surface, COMMIT, &[]);
    assert_eq!(labeling.state(true), Type::None);
}

#[test]
fn requests_after_the_surface_is_destroyed_are_ignored() {
    let mut labeling = Labeling::new();
    labeling.client.send(labeling.surface, SURFACE_DESTROY, &[]);
    labeling.client.messages();
    labeling.set(VIDEO);
    labeling.client.send(labeling.label, DESTROY, &[]);
    assert!(labeling.client.protocol_error().is_none());
}
