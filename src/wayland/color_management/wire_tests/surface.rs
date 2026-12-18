// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_color_management_surface_v1` and the feedback object

use super::*;
use crate::wayland::{color_management::ColorSurfaceCachedState, compositor::with_states};

const SURFACE_DESTROY: u16 = 0;
const SET_IMAGE_DESCRIPTION: u16 = 1;
const UNSET_IMAGE_DESCRIPTION: u16 = 2;
const WL_SURFACE_DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const FEEDBACK_DESTROY: u16 = 0;
const GET_PREFERRED: u16 = 1;
const GET_PREFERRED_PARAMETRIC: u16 = 2;
const PREFERRED_CHANGED: u16 = 0;
const PREFERRED_CHANGED2: u16 = 1;
const PERCEPTUAL: u32 = 0;
const RELATIVE: u32 = 1;
const RENDER_INTENT: u32 = 0;
const SURFACE_INERT: u32 = 2;
const FEEDBACK_INERT: u32 = 0;

struct Painted {
    colors: Colors,
    surface: u32,
    color: u32,
    description: u32,
}

impl Painted {
    fn new() -> Self {
        let mut colors = Colors::new();
        let surface = colors.client.new_surface();
        let color = colors.client.make(colors.manager, GET_SURFACE, &[], &[surface]);
        let description = colors.output_description();
        Self {
            colors,
            surface,
            color,
            description,
        }
    }

    fn set(&mut self, intent: u32) {
        self.colors
            .client
            .send(self.color, SET_IMAGE_DESCRIPTION, &[self.description, intent]);
    }

    fn described(&mut self, current: bool) -> Option<ImageDescription> {
        let surface = self.colors.client.server_surface(self.surface);
        with_states(&surface, |states| {
            let mut guard = states.cached_state.get::<ColorSurfaceCachedState>();
            if current { guard.current() } else { guard.pending() }
                .description()
                .copied()
        })
    }
}

#[test]
fn a_surface_has_no_description_until_the_client_sets_one() {
    let mut painted = Painted::new();
    assert_eq!(painted.described(false), None);
    assert_eq!(painted.described(true), None);
}

#[test]
fn the_description_waits_for_the_commit() {
    let mut painted = Painted::new();
    painted.set(PERCEPTUAL);
    assert_eq!(painted.described(false), Some(ImageDescription::srgb()));
    assert_eq!(painted.described(true), None);
    painted.colors.client.send(painted.surface, COMMIT, &[]);
    assert_eq!(painted.described(true), Some(ImageDescription::srgb()));
    assert!(painted.colors.client.protocol_error().is_none());
}

#[test]
fn a_render_intent_that_is_not_perceptual_is_an_error() {
    for intent in [RELATIVE, 5, 77] {
        let mut painted = Painted::new();
        painted.set(intent);
        assert_eq!(
            painted.colors.client.protocol_error(),
            Some((painted.color, RENDER_INTENT)),
            "{intent}"
        );
    }
}

#[test]
fn unsetting_takes_the_description_off_at_the_next_commit() {
    let mut painted = Painted::new();
    painted.set(PERCEPTUAL);
    painted.colors.client.send(painted.surface, COMMIT, &[]);
    painted
        .colors
        .client
        .send(painted.color, UNSET_IMAGE_DESCRIPTION, &[]);
    assert_eq!(painted.described(false), None);
    assert!(painted.described(true).is_some());
    painted.colors.client.send(painted.surface, COMMIT, &[]);
    assert_eq!(painted.described(true), None);
}

#[test]
fn destroying_the_color_object_takes_the_description_off_and_frees_the_surface() {
    let mut painted = Painted::new();
    painted.set(PERCEPTUAL);
    painted.colors.client.send(painted.color, SURFACE_DESTROY, &[]);
    assert_eq!(painted.described(false), None);
    painted
        .colors
        .client
        .make(painted.colors.manager, GET_SURFACE, &[], &[painted.surface]);
    assert!(painted.colors.client.protocol_error().is_none());
}

#[test]
fn the_requests_after_the_surface_is_destroyed_are_an_inert_error() {
    for request in [SET_IMAGE_DESCRIPTION, UNSET_IMAGE_DESCRIPTION] {
        let mut painted = Painted::new();
        painted
            .colors
            .client
            .send(painted.surface, WL_SURFACE_DESTROY, &[]);
        painted.colors.client.messages();
        let words: &[u32] = if request == SET_IMAGE_DESCRIPTION {
            &[painted.description, PERCEPTUAL]
        } else {
            &[]
        };
        painted.colors.client.send(painted.color, request, words);
        assert_eq!(
            painted.colors.client.protocol_error(),
            Some((painted.color, SURFACE_INERT)),
            "{request}"
        );
    }
}

struct Preferring {
    colors: Colors,
    surface: u32,
    feedback: u32,
}

impl Preferring {
    fn new(colors: Colors) -> Self {
        let mut colors = colors;
        let surface = colors.client.new_surface();
        let feedback = colors
            .client
            .make(colors.manager, GET_SURFACE_FEEDBACK, &[], &[surface]);
        colors.client.messages();
        Self {
            colors,
            surface,
            feedback,
        }
    }
}

#[test]
fn the_preferred_description_is_ready_with_the_identity_of_the_compositor() {
    for request in [GET_PREFERRED, GET_PREFERRED_PARAMETRIC] {
        let mut preferring = Preferring::new(Colors::new());
        let description = preferring
            .colors
            .client
            .make(preferring.feedback, request, &[], &[]);
        assert_eq!(
            preferring.colors.events(description),
            vec![Colors::ready_event(2, &ImageDescription::srgb())],
            "{request}"
        );
    }
}

#[test]
fn the_preferred_description_has_information_to_ask_for() {
    let mut preferring = Preferring::new(Colors::new());
    let description = preferring
        .colors
        .client
        .make(preferring.feedback, GET_PREFERRED, &[], &[]);
    preferring.colors.client.make(description, 1, &[], &[]);
    assert!(preferring.colors.client.protocol_error().is_none());
}

#[test]
fn the_feedback_of_a_surface_that_is_gone_is_inert() {
    let mut preferring = Preferring::new(Colors::new());
    preferring
        .colors
        .client
        .send(preferring.surface, WL_SURFACE_DESTROY, &[]);
    preferring.colors.client.messages();
    preferring
        .colors
        .client
        .make(preferring.feedback, GET_PREFERRED, &[], &[]);
    assert_eq!(
        preferring.colors.client.protocol_error(),
        Some((preferring.feedback, FEEDBACK_INERT))
    );
}

#[test]
fn a_change_of_the_preferred_description_reaches_only_the_feedback_of_that_surface() {
    let mut preferring = Preferring::new(Colors::new());
    let other_surface = preferring.colors.client.new_surface();
    let other_feedback = preferring.colors.client.make(
        preferring.colors.manager,
        GET_SURFACE_FEEDBACK,
        &[],
        &[other_surface],
    );
    preferring.colors.client.messages();

    let mut changed = ImageDescription::srgb();
    changed.luminance.max = 203;
    preferring
        .colors
        .client
        .color_preferred_changed(preferring.surface, &changed);
    let messages = preferring.colors.client.messages();
    let identity = changed.identity();
    assert_eq!(
        events_in(&messages, preferring.feedback),
        vec![(PREFERRED_CHANGED2, vec![(identity >> 32) as u32, identity as u32])]
    );
    assert!(events_in(&messages, other_feedback).is_empty());
}

#[test]
fn a_client_of_version_one_hears_the_short_identity_of_the_change() {
    let (colors, _) = Colors::at_version(1);
    let mut preferring = Preferring::new(colors);
    let mut changed = ImageDescription::srgb();
    changed.luminance.max = 203;
    preferring
        .colors
        .client
        .color_preferred_changed(preferring.surface, &changed);
    assert_eq!(
        preferring.colors.events(preferring.feedback),
        vec![(PREFERRED_CHANGED, vec![changed.identity_32()])]
    );
}

#[test]
fn a_destroyed_feedback_hears_nothing() {
    let mut preferring = Preferring::new(Colors::new());
    preferring
        .colors
        .client
        .send(preferring.feedback, FEEDBACK_DESTROY, &[]);
    preferring.colors.client.messages();
    preferring
        .colors
        .client
        .color_preferred_changed(preferring.surface, &ImageDescription::srgb());
    assert!(preferring.colors.events(preferring.feedback).is_empty());
    assert!(preferring.colors.client.protocol_error().is_none());
}
