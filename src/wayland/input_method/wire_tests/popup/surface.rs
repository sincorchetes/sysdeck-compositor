// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The handle of a popup, which the compositor holds

use super::*;

#[test]
fn a_popup_knows_where_it_is_and_what_it_must_not_cover() {
    let mut composing = Composing::new();
    composing.activate();
    let (popup, surface) = composing.popup();
    let role: ZwpInputPopupSurfaceV2 = composing.client.resource(popup);
    let wl_surface: WlSurface = composing.client.resource(surface);
    let shared = std::sync::Arc::new(std::sync::Mutex::new(rectangle(3, 4, 5, 6)));

    let mut surface = PopupSurface::new(role.clone(), wl_surface.clone(), shared, None);

    assert!(surface.alive());
    assert_eq!(surface.wl_surface(), &wl_surface);
    assert!(surface.get_parent().is_none());
    assert_eq!(surface.text_input_rectangle(), rectangle(3, 4, 5, 6));
    assert_eq!(surface.location(), (3, 4).into());

    surface.set_location((9, 9).into());
    assert_eq!(surface.location(), (9, 9).into());
    assert_eq!(surface.text_input_rectangle(), rectangle(3, 4, 5, 6));

    surface.set_text_input_rectangle(10, 11, 12, 13);
    assert_eq!(surface.location(), (10, 11).into());
    assert_eq!(surface.text_input_rectangle(), rectangle(10, 11, 12, 13));
    assert_eq!(
        composing.events(popup),
        vec![(POPUP_TEXT_INPUT_RECTANGLE, vec![10, 11, 12, 13])]
    );
    assert_eq!(surface.clone(), surface);
}

#[test]
fn a_popup_that_was_destroyed_is_not_alive() {
    let mut composing = Composing::new();
    let (popup, surface) = composing.popup();
    let role: ZwpInputPopupSurfaceV2 = composing.client.resource(popup);
    let wl_surface: WlSurface = composing.client.resource(surface);
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Rectangle::default()));
    let handle = PopupSurface::new(role, wl_surface, shared, None);
    assert!(handle.alive());

    composing.client.send(popup, POPUP_DESTROY, &[]);
    composing.client.messages();

    assert!(!handle.alive());
}

#[test]
fn two_popups_are_equal_only_when_they_are_the_same_role_object() {
    let mut composing = Composing::new();
    let (first, first_surface) = composing.popup();
    let (second, second_surface) = composing.popup();
    let popup = |id: u32, surface: u32| {
        PopupSurface::new(
            composing.client.resource::<ZwpInputPopupSurfaceV2>(id),
            composing.client.resource::<WlSurface>(surface),
            Default::default(),
            None,
        )
    };

    assert_eq!(popup(first, first_surface), popup(first, second_surface));
    assert_ne!(popup(first, first_surface), popup(second, first_surface));
}
