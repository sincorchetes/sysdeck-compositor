// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The explicit grab of a popup: who may take it, what it says of itself and how it ends

use super::*;
use crate::wayland::fuzz::FuzzState;

const NOT_THE_TOPMOST_POPUP: u32 = 2;

/// A grab of the popup `kind`, taken with this serial
fn grab_of(menus: &mut Menus, kind: &PopupKind, number: u32) -> Result<PopupGrab<FuzzState>, PopupGrabError> {
    let seat = menus.shell.client.seat();
    let root = menus.root();
    menus
        .manager
        .grab_popup(root, kind.clone(), &seat, serial(number))
}

#[test]
fn the_first_popup_of_a_toplevel_can_be_grabbed() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));

    let grab = grab_of(&mut menus, &kind, 5).expect("a grab");

    assert_eq!(grab.serial(), serial(5));
    assert_eq!(grab.previous_serial(), None);
    assert!(!grab.has_ended());
    assert_eq!(grab.current_grab(), Some(menus.surface_of(window)));
    assert_eq!(grab.keyboard_grab_start_data().focus, Some(menus.root()));
    assert_eq!(
        grab.pointer_grab_start_data()
            .focus
            .as_ref()
            .map(|focus| focus.0.clone()),
        Some(menus.root())
    );
    assert_eq!(menus.manager.kept().2, 1);
}

#[test]
fn a_popup_of_the_popup_that_is_grabbed_can_be_grabbed_and_remembers_the_serial_before() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let _first_grab = grab_of(&mut menus, &first_kind, 5).expect("a grab");
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));

    let grab = grab_of(&mut menus, &second_kind, 6).expect("a nested grab");

    assert_eq!(grab.serial(), serial(6));
    assert_eq!(grab.previous_serial(), Some(serial(5)));
    assert_eq!(grab.current_grab(), Some(menus.surface_of(second)));
    assert_eq!(menus.manager.kept().2, 1, "one store for the seat");
}

#[test]
fn a_popup_of_a_popup_that_took_no_grab_cannot_be_grabbed_and_the_client_is_told_off() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));

    let result = grab_of(&mut menus, &second_kind, 6);

    assert!(matches!(result, Err(PopupGrabError::NotTheTopmostPopup)));
    let (object, code) = menus.shell.client.protocol_error().expect("an error");
    assert_eq!(object, second.surface);
    assert_eq!(code, NOT_THE_TOPMOST_POPUP);
}

#[test]
fn a_popup_of_a_popup_that_was_dismissed_cannot_be_grabbed_and_is_dismissed_too() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let mut first_grab = grab_of(&mut menus, &first_kind, 5).expect("a grab");
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    first_grab.ungrab(PopupUngrabStrategy::All);

    let result = grab_of(&mut menus, &second_kind, 6);

    assert!(matches!(result, Err(PopupGrabError::ParentDismissed)));
    assert_eq!(menus.events(second), vec![(POPUP_DONE, vec![])]);
}

#[test]
fn a_popup_made_on_a_popup_that_was_dismissed_is_dismissed_when_it_asks_for_a_grab() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let mut first_grab = grab_of(&mut menus, &first_kind, 5).expect("a grab");
    first_grab.ungrab(PopupUngrabStrategy::All);
    menus.shell.client.messages();
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    menus.shell.client.messages();

    let result = grab_of(&mut menus, &second_kind, 6);

    assert!(matches!(result, Err(PopupGrabError::ParentDismissed)));
    assert_eq!(menus.events(second), vec![(POPUP_DONE, vec![])]);
}

#[test]
fn a_grab_with_a_root_that_is_not_the_one_of_the_popup_is_refused() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    let other = menus.shell.client.new_surface();
    let other = menus.shell.client.resource::<WlSurface>(other);
    let seat = menus.shell.client.seat();

    let result = menus
        .manager
        .grab_popup::<FuzzState>(other, kind, &seat, serial(5));

    assert!(matches!(result, Err(PopupGrabError::InvalidGrab)));
    assert!((menus.manager.kept().2 == 0));
}

#[test]
fn ungrabbing_the_topmost_dismisses_it_and_gives_the_one_below() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let _first_grab = grab_of(&mut menus, &first_kind, 5).expect("a grab");
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    let mut grab = grab_of(&mut menus, &second_kind, 6).expect("a nested grab");
    menus.shell.client.messages();

    let below = grab.ungrab(PopupUngrabStrategy::Topmost);

    assert_eq!(below, Some(menus.surface_of(first)));
    let told = menus.events_of(&[second, first]);
    assert_eq!(told[0], vec![(POPUP_DONE, vec![])]);
    assert_eq!(told[1], vec![]);
    assert!(!grab.has_ended());
    assert_eq!(grab.current_grab(), Some(menus.surface_of(first)));
}

#[test]
fn ungrabbing_all_dismisses_the_chain_and_gives_the_root() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let _first_grab = grab_of(&mut menus, &first_kind, 5).expect("a grab");
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    let mut grab = grab_of(&mut menus, &second_kind, 6).expect("a nested grab");
    menus.shell.client.messages();

    let root = grab.ungrab(PopupUngrabStrategy::All);

    assert_eq!(root, Some(menus.root()));
    let told = menus.events_of(&[second, first]);
    assert_eq!(told[0], vec![(POPUP_DONE, vec![])]);
    assert_eq!(told[1], vec![(POPUP_DONE, vec![])]);
    assert!(grab.has_ended());
    assert_eq!(
        grab.current_grab(),
        Some(menus.root()),
        "the root when nothing is grabbed"
    );
}

#[test]
fn ungrabbing_when_nothing_is_grabbed_gives_the_root() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    let mut grab = grab_of(&mut menus, &kind, 5).expect("a grab");
    grab.ungrab(PopupUngrabStrategy::All);

    assert_eq!(grab.ungrab(PopupUngrabStrategy::Topmost), Some(menus.root()));
    assert_eq!(grab.ungrab(PopupUngrabStrategy::All), Some(menus.root()));
}

#[test]
fn a_grab_ends_when_the_client_destroys_the_popup_and_the_cleanup_forgets_it() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    let grab = grab_of(&mut menus, &kind, 5).expect("a grab");
    menus.destroy(window);
    menus.shell.client.messages();

    menus.manager.cleanup();

    assert!(grab.has_ended());
    assert!((menus.manager.kept().2 == 0));
}

#[test]
fn a_grab_ends_when_its_root_is_gone() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    let grab = grab_of(&mut menus, &kind, 5).expect("a grab");

    menus.shell.client.disconnect();

    assert!(grab.has_ended());
}

#[test]
fn a_grab_and_its_pieces_can_be_printed_and_cloned() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    let grab = grab_of(&mut menus, &kind, 5).expect("a grab");

    let text = format!("{grab:?}");
    let keyboard = format!("{:?}", PopupKeyboardGrab::new(&grab));
    let pointer = format!("{:?}", PopupPointerGrab::new(&grab));

    assert!(text.starts_with("PopupGrab"), "{text}");
    assert!(text.contains("previous_serial"), "{text}");
    assert!(keyboard.starts_with("PopupKeyboardGrab"), "{keyboard}");
    assert!(pointer.starts_with("PopupPointerGrab"), "{pointer}");
    assert_eq!(grab.clone().serial(), serial(5));
}
