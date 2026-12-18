// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_alpha_modifier_v1` through a fake client

use super::AlphaModifierSurfaceCachedState;
use crate::wayland::{compositor::with_states, fuzz::client::FuzzClient};

const GET_SURFACE: u16 = 1;
const DESTROY: u16 = 0;
const SET_MULTIPLIER: u16 = 1;
const SURFACE_DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const ALREADY_CONSTRUCTED: u32 = 0;
const NO_SURFACE: u32 = 0;

struct Fading {
    client: FuzzClient,
    manager: u32,
    surface: u32,
    modifier: u32,
}

impl Fading {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("wp_alpha_modifier_v1")[0];
        let surface = client.new_surface();
        let modifier = client.make(manager, GET_SURFACE, &[], &[surface]);
        client.messages();
        Self {
            client,
            manager,
            surface,
            modifier,
        }
    }

    fn state(&mut self, current: bool) -> AlphaModifierSurfaceCachedState {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            let mut guard = states.cached_state.get::<AlphaModifierSurfaceCachedState>();
            *if current { guard.current() } else { guard.pending() }
        })
    }

    fn multiplier(&mut self, factor: u32) {
        self.client.send(self.modifier, SET_MULTIPLIER, &[factor]);
    }
}

#[test]
fn a_surface_has_no_multiplier_until_the_client_sets_one() {
    let mut fading = Fading::new();
    assert!(fading.client.protocol_error().is_none());
    assert_eq!(fading.state(false).multiplier(), None);
    assert_eq!(fading.state(true).multiplier(), None);
}

#[test]
fn the_multiplier_waits_for_the_commit() {
    let mut fading = Fading::new();
    fading.multiplier(1234);
    assert_eq!(fading.state(false).multiplier(), Some(1234));
    assert_eq!(fading.state(true).multiplier(), None);

    fading.client.send(fading.surface, COMMIT, &[]);
    assert_eq!(fading.state(true).multiplier(), Some(1234));
    assert!(fading.client.protocol_error().is_none());
}

#[test]
fn the_last_multiplier_before_the_commit_is_the_one_that_counts() {
    let mut fading = Fading::new();
    fading.multiplier(10);
    fading.multiplier(20);
    fading.client.send(fading.surface, COMMIT, &[]);
    assert_eq!(fading.state(true).multiplier(), Some(20));
}

#[test]
fn the_multiplier_is_a_fraction_of_the_largest_value() {
    let mut fading = Fading::new();
    for (factor, fraction) in [(0, 0.0), (u32::MAX, 1.0), (u32::MAX / 2 + 1, 0.5)] {
        fading.multiplier(factor);
        let state = fading.state(false);
        assert_eq!(state.multiplier(), Some(factor));
        assert!((state.multiplier_f32().unwrap() - fraction as f32).abs() < 1e-6);
        assert!((state.multiplier_f64().unwrap() - fraction).abs() < 1e-6);
    }
    assert!(fading.client.protocol_error().is_none());
}

#[test]
fn a_surface_without_a_multiplier_has_no_fraction() {
    let state = AlphaModifierSurfaceCachedState::default();
    assert_eq!(state.multiplier_f32(), None);
    assert_eq!(state.multiplier_f64(), None);
}

#[test]
fn a_second_modifier_for_the_same_surface_is_an_error_of_the_manager() {
    let mut fading = Fading::new();
    fading
        .client
        .make(fading.manager, GET_SURFACE, &[], &[fading.surface]);
    assert_eq!(
        fading.client.protocol_error(),
        Some((fading.manager, ALREADY_CONSTRUCTED))
    );
}

#[test]
fn a_new_modifier_is_allowed_after_the_first_is_destroyed() {
    let mut fading = Fading::new();
    fading.client.send(fading.modifier, DESTROY, &[]);
    fading
        .client
        .make(fading.manager, GET_SURFACE, &[], &[fading.surface]);
    assert!(fading.client.protocol_error().is_none());
}

#[test]
fn destroying_the_modifier_takes_the_multiplier_away_at_the_next_commit() {
    let mut fading = Fading::new();
    fading.multiplier(77);
    fading.client.send(fading.surface, COMMIT, &[]);
    fading.client.send(fading.modifier, DESTROY, &[]);
    assert_eq!(fading.state(false).multiplier(), None);
    assert_eq!(fading.state(true).multiplier(), Some(77));

    fading.client.send(fading.surface, COMMIT, &[]);
    assert_eq!(fading.state(true).multiplier(), None);
    assert!(fading.client.protocol_error().is_none());
}

#[test]
fn a_request_after_the_surface_is_destroyed_is_a_no_surface_error() {
    for request in [SET_MULTIPLIER, DESTROY] {
        let mut fading = Fading::new();
        fading.client.send(fading.surface, SURFACE_DESTROY, &[]);
        fading.client.messages();
        let words: &[u32] = if request == SET_MULTIPLIER { &[5] } else { &[] };
        fading.client.send(fading.modifier, request, words);
        assert_eq!(
            fading.client.protocol_error(),
            Some((fading.modifier, NO_SURFACE)),
            "{request}"
        );
    }
}
