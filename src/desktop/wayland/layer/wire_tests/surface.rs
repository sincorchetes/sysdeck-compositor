// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A layer surface as the compositor sees it: what it asked for, its boxes, who it is and its frames

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    time::Duration,
};

use super::*;
use crate::wayland::seat::WaylandFocus;

const SURFACE_FRAME: u16 = 3;
const CALLBACK_DONE: u16 = 0;

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn a_layer_says_what_the_client_asked_for() {
    let mut shelf = Shelf::new();
    let panel = shelf.unconfigured(
        Ask::new(TOP | LEFT, (10, 20), 7)
            .on(OVERLAY_LAYER)
            .margin(1, 2, 3, 4),
    );
    shelf.commit(panel);
    shelf
        .client
        .send(panel.layer_surface, SET_KEYBOARD_INTERACTIVITY, &[1]);
    shelf.commit(panel);

    let (namespace, layer, state, focus) = shelf.with_map(|_, layers| {
        (
            layers[0].namespace().to_owned(),
            layers[0].layer(),
            layers[0].cached_state(),
            layers[0].can_receive_keyboard_focus(),
        )
    });

    assert_eq!(namespace, "panel");
    assert_eq!(layer, WlrLayer::Overlay);
    assert_eq!(state.anchor, Anchor::TOP | Anchor::LEFT);
    assert_eq!(state.exclusive_zone, ExclusiveZone::Exclusive(7));
    assert_eq!(state.size, (10, 20).into());
    assert_eq!(
        (
            state.margin.top,
            state.margin.right,
            state.margin.bottom,
            state.margin.left
        ),
        (1, 2, 3, 4)
    );
    assert!(focus);
}

#[test]
fn a_layer_that_wants_no_keyboard_cannot_get_the_focus() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP, (10, 20), 0));

    assert!(!shelf.with_map(|_, layers| layers[0].can_receive_keyboard_focus()));
}

#[test]
fn a_layer_is_the_same_as_itself_and_not_as_another_and_is_alive_until_its_client_goes() {
    let mut shelf = Shelf::new();
    let first = shelf.panel(Ask::new(TOP, (10, 20), 0));
    shelf.panel(Ask::new(BOTTOM, (10, 20), 0));

    let (same, different, hashes_apart, alive, surface) = shelf.with_map(|_, layers| {
        (
            layers[0] == layers[0].clone(),
            layers[0] == layers[1],
            hash_of(&layers[0]) != hash_of(&layers[1]) && hash_of(&layers[0]) == hash_of(&layers[0].clone()),
            layers[0].alive(),
            WaylandFocus::wl_surface(&layers[0]).map(|surface| surface.into_owned()),
        )
    });
    assert!(same && !different && hashes_apart && alive);
    assert_eq!(surface, Some(shelf.client.resource::<WlSurface>(first.surface)));

    shelf.client.disconnect();
    assert!(!shelf.with_map(|_, layers| layers[0].alive()));
}

#[test]
fn the_boxes_of_a_layer_are_those_of_its_buffer() {
    let mut shelf = Shelf::new();
    shelf.corner();

    let (geometry, bbox, with_popups) = shelf.with_map(|_, layers| {
        (
            layers[0].geometry(),
            layers[0].bbox(),
            layers[0].bbox_with_popups(),
        )
    });

    assert_eq!(geometry, rect(0, 0, 16, 16));
    assert_eq!(bbox, rect(0, 0, 16, 16));
    assert_eq!(with_popups, rect(0, 0, 16, 16));
}

#[test]
fn a_layer_without_a_buffer_has_empty_boxes() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP, (10, 20), 0));

    let (geometry, bbox) = shelf.with_map(|_, layers| (layers[0].geometry(), layers[0].bbox()));

    assert_eq!(geometry, rect(0, 0, 0, 0));
    assert_eq!(bbox, rect(0, 0, 0, 0));
}

#[test]
fn the_surface_under_a_point_is_found_relative_to_the_layer() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();
    let surface = shelf.client.resource::<WlSurface>(panel.surface);

    let (inside, outside, popups_only) = shelf.with_map(|_, layers| {
        (
            layers[0].surface_under((5.0, 5.0), WindowSurfaceType::ALL),
            layers[0].surface_under((50.0, 50.0), WindowSurfaceType::ALL),
            layers[0].surface_under((5.0, 5.0), WindowSurfaceType::POPUP),
        )
    });

    assert_eq!(inside, Some((surface, (0, 0).into())));
    assert!(outside.is_none());
    assert!(popups_only.is_none());
}

/// A frame callback the client asked for and what the compositor sends: the time of the frame
fn frame_sent_at(shelf: &mut Shelf, panel: Panel, millis: u64, not_seen: bool) -> Vec<(u16, Vec<u32>)> {
    let output = shelf.client.layer_output();
    let callback = shelf.client.make(panel.surface, SURFACE_FRAME, &[], &[]);
    shelf.commit(panel);
    shelf.client.messages();
    shelf.with_map(|_, layers| {
        layers[0].send_frame(
            &output,
            Duration::from_millis(millis),
            Some(Duration::from_secs(1)),
            |_, _| (!not_seen).then(|| output.clone()),
        );
    });
    events_in(&shelf.client.messages(), callback)
}

#[test]
fn a_layer_that_is_on_the_output_is_sent_the_frame_it_asked_for_every_time() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();

    assert_eq!(
        frame_sent_at(&mut shelf, panel, 100, false),
        vec![(CALLBACK_DONE, vec![100])]
    );
    assert_eq!(
        frame_sent_at(&mut shelf, panel, 200, false),
        vec![(CALLBACK_DONE, vec![200])]
    );
}

#[test]
fn a_layer_that_is_on_no_output_is_sent_the_frame_only_when_it_is_overdue() {
    let mut shelf = Shelf::new();
    let panel = shelf.corner();

    assert_eq!(
        frame_sent_at(&mut shelf, panel, 100, true),
        vec![(CALLBACK_DONE, vec![100])],
        "the first is overdue"
    );
    assert_eq!(
        frame_sent_at(&mut shelf, panel, 600, true),
        vec![],
        "within the throttle of a second"
    );
    assert_eq!(
        frame_sent_at(&mut shelf, panel, 2000, true),
        vec![(CALLBACK_DONE, vec![2000])]
    );
}

#[test]
fn a_layer_without_a_buffer_is_sent_no_frame() {
    let mut shelf = Shelf::new();
    let panel = shelf.panel(Ask::new(TOP, (10, 20), 0));

    assert_eq!(frame_sent_at(&mut shelf, panel, 100, false), vec![]);
}

#[test]
fn the_surfaces_of_a_layer_are_all_given_to_a_function() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP, (10, 20), 0));

    let seen = shelf.with_map(|_, layers| {
        let mut seen = 0;
        layers[0].with_surfaces(|_, _| seen += 1);
        seen
    });

    assert_eq!(seen, 1);
}

#[test]
fn a_layer_can_hold_the_data_of_the_compositor() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP, (10, 20), 0));

    let same = shelf.with_map(|_, layers| {
        layers[0].user_data().insert_if_missing(|| 7u32);
        layers[0].user_data().get::<u32>().copied()
    });

    assert_eq!(same, Some(7));
}

#[test]
fn a_layer_that_was_destroyed_is_dead_and_leaves_the_zone_after_a_cleanup() {
    let mut shelf = Shelf::new();
    let panel = shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    shelf.client.send(panel.layer_surface, LAYER_SURFACE_DESTROY, &[]);

    assert!(!shelf.with_map(|_, layers| layers[0].alive()));
    shelf.with_map(|map, _| map.cleanup());
    assert_eq!(shelf.zone(), rect(0, 0, 1920, 1080));
}

#[test]
fn a_layer_acks_the_configure_it_was_sent() {
    let mut shelf = Shelf::new();
    let panel = shelf.unconfigured(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    shelf.commit(panel);

    // the first commit is answered with the first configure and then with the one of the size it was given
    let events = events_in(&shelf.client.messages(), panel.layer_surface);
    let last = events.last().expect("a configure");
    assert_eq!(last.0, CONFIGURE);
    assert_eq!(last.1[1..], [1920, 30]);

    shelf
        .client
        .send(panel.layer_surface, ACK_CONFIGURE, &[last.1[0]]);
    assert_eq!(shelf.client.protocol_error(), None);
}
