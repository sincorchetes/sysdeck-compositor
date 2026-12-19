// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Where the map puts a layer: its anchors, size and margins, and what it takes of the output

use super::*;

/// Where one layer ends up on an output of 1920 by 1080 and what is left of the output
fn arranged_with(ask: Ask) -> (Rectangle<i32, Logical>, Rectangle<i32, Logical>) {
    let mut shelf = Shelf::new();
    shelf.panel(ask);
    (shelf.arranged(0), shelf.zone())
}

#[test]
fn a_bar_on_the_top_edge_takes_the_width_of_the_output_and_its_height_off_the_top() {
    let (geometry, zone) = arranged_with(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));

    assert_eq!(geometry, rect(0, 0, 1920, 30));
    assert_eq!(zone, rect(0, 30, 1920, 1050));
}

#[test]
fn a_bar_on_the_bottom_edge_takes_its_height_off_the_bottom() {
    let (geometry, zone) = arranged_with(Ask::new(BOTTOM | LEFT | RIGHT, (0, 40), 40));

    assert_eq!(geometry, rect(0, 1040, 1920, 40));
    assert_eq!(zone, rect(0, 0, 1920, 1040));
}

#[test]
fn a_bar_on_the_left_edge_takes_its_width_off_the_left() {
    let (geometry, zone) = arranged_with(Ask::new(TOP | BOTTOM | LEFT, (50, 0), 50));

    assert_eq!(geometry, rect(0, 0, 50, 1080));
    assert_eq!(zone, rect(50, 0, 1870, 1080));
}

#[test]
fn a_bar_on_the_right_edge_takes_its_width_off_the_right() {
    let (geometry, zone) = arranged_with(Ask::new(TOP | BOTTOM | RIGHT, (60, 0), 60));

    assert_eq!(geometry, rect(1860, 0, 60, 1080));
    assert_eq!(zone, rect(0, 0, 1860, 1080));
}

#[test]
fn the_margins_move_a_bar_from_its_edges_and_are_taken_off_the_zone_with_it() {
    // top 3, right 5, bottom 7, left 11
    let (geometry, zone) = arranged_with(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30).margin(3, 5, 7, 11));

    assert_eq!(geometry, rect(11, 3, 1904, 30));
    assert_eq!(zone, rect(0, 33, 1920, 1047));
}

#[test]
fn the_margin_of_the_edge_a_bar_sits_on_is_taken_off_the_zone() {
    let bottom = arranged_with(Ask::new(BOTTOM | LEFT | RIGHT, (0, 40), 40).margin(3, 5, 7, 11));
    assert_eq!(bottom.0, rect(11, 1033, 1904, 40));
    assert_eq!(bottom.1, rect(0, 0, 1920, 1033));

    let right = arranged_with(Ask::new(TOP | BOTTOM | RIGHT, (60, 0), 60).margin(3, 9, 7, 11));
    assert_eq!(right.0, rect(1851, 3, 60, 1070));
    assert_eq!(right.1, rect(0, 0, 1851, 1080));

    let left = arranged_with(Ask::new(TOP | BOTTOM | LEFT, (50, 0), 50).margin(3, 9, 7, 13));
    assert_eq!(left.0, rect(13, 3, 50, 1070));
    assert_eq!(left.1, rect(63, 0, 1857, 1080));
}

#[test]
fn a_layer_with_a_size_and_no_anchor_is_centered() {
    let (geometry, zone) = arranged_with(Ask::new(0, (200, 100), 0));

    assert_eq!(geometry, rect(860, 490, 200, 100));
    assert_eq!(zone, rect(0, 0, 1920, 1080));
}

#[test]
fn a_layer_anchored_to_a_corner_sits_in_it() {
    let (bottom_right, _) = arranged_with(Ask::new(BOTTOM | RIGHT, (100, 50), 0));
    assert_eq!(bottom_right, rect(1820, 1030, 100, 50));

    let (top_left, _) = arranged_with(Ask::new(TOP | LEFT, (100, 50), 0).margin(3, 5, 7, 11));
    assert_eq!(top_left, rect(11, 3, 100, 50));
}

#[test]
fn a_layer_anchored_to_both_sides_is_centered_between_its_margins() {
    let (horizontal, _) = arranged_with(Ask::new(LEFT | RIGHT, (400, 100), 0).margin(3, 5, 7, 11));
    assert_eq!(horizontal, rect(763, 490, 400, 100));

    let (vertical, _) = arranged_with(Ask::new(TOP | BOTTOM, (100, 200), 0).margin(3, 5, 7, 11));
    assert_eq!(vertical, rect(910, 438, 100, 200));
}

#[test]
fn a_layer_cannot_be_bigger_than_the_space_it_has_left_after_its_margins() {
    let (geometry, _) =
        arranged_with(Ask::new(TOP | LEFT | RIGHT | BOTTOM, (5000, 5000), 0).margin(3, 5, 7, 11));

    assert_eq!(geometry, rect(11, 3, 1904, 1070));
}

#[test]
fn a_layer_with_no_exclusive_zone_leaves_the_zone_as_it_was() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));

    // a layer that does not care for the zone takes the whole output, one that is neutral the zone that is left
    shelf.panel(Ask::new(TOP | BOTTOM | LEFT | RIGHT, (0, 0), -1));
    shelf.panel(Ask::new(TOP | BOTTOM | LEFT | RIGHT, (0, 0), 0));

    assert_eq!(shelf.arranged(1), rect(0, 0, 1920, 1080));
    assert_eq!(shelf.arranged(2), rect(0, 30, 1920, 1050));
    assert_eq!(shelf.zone(), rect(0, 30, 1920, 1050));
}

#[test]
fn the_exclusive_layers_of_the_higher_layers_take_their_zone_first() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 20), 20).on(BOTTOM_LAYER));
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30).on(TOP_LAYER));

    assert_eq!(shelf.arranged(1), rect(0, 0, 1920, 30));
    assert_eq!(shelf.arranged(0), rect(0, 30, 1920, 20));
    assert_eq!(shelf.zone(), rect(0, 50, 1920, 1030));
}

#[test]
fn an_exclusive_zone_with_no_edge_to_take_it_from_claims_nothing() {
    // anchored to two opposite edges only: no edge is implied
    let (geometry, zone) = arranged_with(Ask::new(LEFT | RIGHT, (0, 30), 30));

    assert_eq!(geometry, rect(0, 525, 1920, 30));
    assert_eq!(zone, rect(0, 0, 1920, 1080));
}

#[test]
fn an_edge_that_is_asked_for_is_the_one_the_zone_is_taken_from() {
    let mut shelf = Shelf::new();
    let panel = shelf.unconfigured(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    shelf
        .client
        .send(panel.layer_surface, SET_EXCLUSIVE_EDGE, &[LEFT]);
    shelf.commit(panel);

    assert_eq!(shelf.zone(), rect(30, 0, 1890, 1080));
}

#[test]
fn arranging_again_changes_nothing_until_the_output_changes() {
    let mut shelf = Shelf::new();
    shelf.panel(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));

    assert!(!shelf.with_map(|map, _| map.arrange()));

    let output = shelf.client.layer_output();
    output.change_current_state(
        Some(Mode {
            size: (1280, 720).into(),
            refresh: 60000,
        }),
        None,
        None,
        None,
    );
    assert!(shelf.with_map(|map, _| map.arrange()));
    assert_eq!(shelf.arranged(0), rect(0, 0, 1280, 30));
    assert_eq!(shelf.zone(), rect(0, 30, 1280, 690));
}

#[test]
fn a_layer_that_is_resized_is_sent_a_configure_only_once_it_has_been_configured() {
    let mut shelf = Shelf::new();
    let panel = shelf.unconfigured(Ask::new(TOP | LEFT | RIGHT, (0, 30), 30));
    let output = shelf.client.layer_output();
    let narrower = Mode {
        size: (1280, 720).into(),
        refresh: 60000,
    };

    output.change_current_state(Some(narrower), None, None, None);
    shelf.with_map(|map, _| map.arrange());
    let before = events_in(&shelf.client.messages(), panel.layer_surface);
    assert_eq!(before, vec![], "nothing before the first commit");

    shelf.commit(panel);
    shelf.client.messages();
    output.change_current_state(
        Some(Mode {
            size: (800, 600).into(),
            refresh: 60000,
        }),
        None,
        None,
        None,
    );
    shelf.with_map(|map, _| map.arrange());

    let after = events_in(&shelf.client.messages(), panel.layer_surface);
    assert_eq!(after.len(), 1, "{after:?}");
    assert_eq!(after[0].0, CONFIGURE);
    assert_eq!(after[0].1[1..], [800, 30]);
}
