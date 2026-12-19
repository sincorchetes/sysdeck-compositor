// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The boxes of a window and the surface under a point, with and without popups

use super::*;
use crate::desktop::{PopupKind, WindowSurfaceType};

/// A window of 16 by 16 pixels with a popup of 4 by 4 at (100, 200) whose own geometry starts at (1, 1)
fn with_a_popup() -> (Windowed, PopupKind, u32) {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let (popup, kind) = windowed.menus.menu();
    windowed.menus.map(popup, &kind, (100, 200));
    windowed
        .menus
        .shell
        .client
        .send(popup.xdg_surface, SET_WINDOW_GEOMETRY, &[1, 1, 4, 4]);
    windowed
        .menus
        .shell
        .client
        .send(popup.surface, SURFACE_COMMIT, &[]);
    windowed.menus.shell.client.messages();
    (windowed, kind, popup.surface)
}

#[test]
fn the_box_of_a_window_is_updated_when_it_commits_and_not_before() {
    let mut windowed = Windowed::new();
    assert_eq!(windowed.window.bbox(), rect(0, 0, 0, 0));

    windowed.show(16, 16);

    assert_eq!(windowed.window.bbox(), rect(0, 0, 16, 16));
}

#[test]
fn the_geometry_is_the_one_the_client_set_inside_the_box_and_else_the_box() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    assert_eq!(windowed.window.geometry(), rect(0, 0, 16, 16));

    windowed.set_geometry(2, 3, 8, 8);
    assert_eq!(windowed.window.geometry(), rect(2, 3, 8, 8));

    windowed.set_geometry(10, 10, 100, 100);
    assert_eq!(windowed.window.geometry(), rect(10, 10, 6, 6));
}

#[test]
fn the_box_with_popups_holds_the_popups_where_they_are_from_the_geometry_of_the_window() {
    let (mut windowed, _, _) = with_a_popup();
    // (100, 200) of the popup, less (1, 1) of its geometry, and 4 by 4 of buffer
    assert_eq!(windowed.window.bbox_with_popups(), rect(0, 0, 103, 203));

    windowed.set_geometry(2, 3, 8, 8);

    // and (2, 3) of the geometry of the window more
    assert_eq!(windowed.window.bbox_with_popups(), rect(0, 0, 105, 206));
}

#[test]
fn the_box_with_popups_is_the_box_when_there_are_none() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);

    assert_eq!(windowed.window.bbox_with_popups(), rect(0, 0, 16, 16));
}

#[test]
fn the_surface_under_a_point_is_the_one_the_window_has_there_and_nothing_outside() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);

    let (inside, outside, popups_only) = (
        windowed.window.surface_under((5.0, 5.0), WindowSurfaceType::ALL),
        windowed
            .window
            .surface_under((50.0, 50.0), WindowSurfaceType::ALL),
        windowed
            .window
            .surface_under((5.0, 5.0), WindowSurfaceType::POPUP),
    );

    assert_eq!(inside, Some((windowed.surface(), (0, 0).into())));
    assert!(outside.is_none());
    assert!(popups_only.is_none());
}

#[test]
fn the_surface_under_a_point_of_a_popup_is_the_popup_and_where_it_is() {
    let (mut windowed, _, popup_surface) = with_a_popup();
    let popup = windowed.menus.shell.client.resource::<WlSurface>(popup_surface);

    let found = windowed
        .window
        .surface_under((102.0, 202.0), WindowSurfaceType::ALL);
    assert_eq!(found, Some((popup.clone(), (99, 199).into())));
    assert!(
        windowed
            .window
            .surface_under((102.0, 202.0), WindowSurfaceType::TOPLEVEL)
            .is_none()
    );

    windowed.set_geometry(2, 3, 8, 8);
    let moved = windowed
        .window
        .surface_under((103.0, 204.0), WindowSurfaceType::POPUP);
    assert_eq!(moved, Some((popup, (101, 202).into())));
}

#[test]
fn the_surfaces_of_a_window_are_its_own_and_those_of_its_popups() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let mut alone = 0;
    windowed.window.with_surfaces(|_, _| alone += 1);

    let (windowed_with_popup, _, _) = with_a_popup();
    let mut with_popup = 0;
    windowed_with_popup.window.with_surfaces(|_, _| with_popup += 1);

    assert_eq!((alone, with_popup), (1, 2));
}

#[test]
fn a_window_says_whether_a_point_is_in_its_input_region() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);

    assert!(SpaceElement::is_in_input_region(
        &windowed.window,
        &(5.0, 5.0).into()
    ));
    assert!(!SpaceElement::is_in_input_region(
        &windowed.window,
        &(50.0, 50.0).into()
    ));
}

#[test]
fn a_window_as_an_element_has_the_geometry_and_the_box_with_popups_of_the_window() {
    let (mut windowed, _, _) = with_a_popup();
    windowed.set_geometry(2, 3, 8, 8);

    assert_eq!(SpaceElement::geometry(&windowed.window), rect(2, 3, 8, 8));
    assert_eq!(
        SpaceElement::bbox(&windowed.window),
        windowed.window.bbox_with_popups()
    );
    assert_ne!(SpaceElement::bbox(&windowed.window), windowed.window.bbox());
}

#[test]
fn a_window_as_an_element_is_activated_and_deactivated() {
    let windowed = Windowed::new();

    SpaceElement::set_activate(&windowed.window, false);
    assert!(
        !windowed.window.set_activated(false),
        "it was deactivated already"
    );

    SpaceElement::set_activate(&windowed.window, true);
    assert!(!windowed.window.set_activated(true), "it was activated already");
}
