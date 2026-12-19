// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The default grabs of the pointer and the keyboard of a popup: the focus they keep and when they end

use super::*;
use crate::{input::pointer::Focus, wayland::fuzz::FuzzState};

const KEY_A: u32 = 38;

/// A popup that was mapped and grabbed, with the keyboard and the pointer grabbed by it
pub(super) struct Grabbed {
    pub(super) menus: Menus,
    pub(super) popup: PopupWindow,
    pub(super) grab: PopupGrab<FuzzState>,
}

impl Grabbed {
    pub(super) fn new() -> Self {
        let mut menus = Menus::new();
        let (popup, kind) = menus.menu();
        menus.map(popup, &kind, (7, 9));
        let seat = menus.shell.client.seat();
        let grab = menus
            .manager
            .grab_popup::<FuzzState>(menus.root(), kind, &seat, serial(5))
            .expect("a grab");
        let (keyboard, pointer) = (PopupKeyboardGrab::new(&grab), PopupPointerGrab::new(&grab));
        menus
            .shell
            .client
            .with_keyboard(|handle, data| handle.set_grab(data, keyboard, serial(5)));
        menus
            .shell
            .client
            .with_pointer(|handle, data| handle.set_grab(data, pointer, serial(5), Focus::Keep));
        menus.shell.client.messages();
        Self { menus, popup, grab }
    }

    fn keyboard_focus(&mut self) -> Option<WlSurface> {
        self.menus
            .shell
            .client
            .with_keyboard(|handle, _| handle.current_focus())
    }

    fn pointer_focus(&mut self) -> Option<WlSurface> {
        self.menus
            .shell
            .client
            .with_pointer(|handle, _| handle.current_focus())
    }

    fn keyboard_grabbed(&mut self) -> bool {
        self.menus
            .shell
            .client
            .with_keyboard(|handle, _| handle.is_grabbed())
    }

    fn pointer_grabbed(&mut self) -> bool {
        self.menus
            .shell
            .client
            .with_pointer(|handle, _| handle.is_grabbed())
    }

    fn popup_surface(&self) -> WlSurface {
        self.menus.surface_of(self.popup)
    }
}

#[test]
fn a_key_moves_the_focus_of_the_keyboard_to_the_popup_that_is_grabbed() {
    let mut grabbed = Grabbed::new();
    assert_eq!(grabbed.keyboard_focus(), None);

    grabbed.menus.shell.client.press_key(KEY_A, true, 9);

    assert_eq!(grabbed.keyboard_focus(), Some(grabbed.popup_surface()));
    assert!(grabbed.keyboard_grabbed());
}

#[test]
fn the_focus_cannot_be_moved_away_from_a_grabbed_popup_but_can_be_put_on_it() {
    let mut grabbed = Grabbed::new();

    grabbed
        .menus
        .shell
        .client
        .keyboard_focus(Some(grabbed.menus.window.surface));
    assert_eq!(
        grabbed.keyboard_focus(),
        None,
        "the toplevel is not the grabbed popup"
    );

    grabbed
        .menus
        .shell
        .client
        .keyboard_focus(Some(grabbed.popup.surface));
    assert_eq!(grabbed.keyboard_focus(), Some(grabbed.popup_surface()));
}

#[test]
fn a_keyboard_grab_whose_popups_are_gone_gives_the_focus_to_the_root_and_ends_with_the_next_key() {
    let mut grabbed = Grabbed::new();
    grabbed.menus.shell.client.press_key(KEY_A, true, 9);
    grabbed.grab.ungrab(PopupUngrabStrategy::All);

    grabbed.menus.shell.client.press_key(KEY_A, false, 10);

    assert_eq!(grabbed.keyboard_focus(), Some(grabbed.menus.root()));
    assert!(!grabbed.keyboard_grabbed());
}

#[test]
fn a_keyboard_grab_that_ended_lets_a_focus_request_through_and_ends() {
    let mut grabbed = Grabbed::new();
    grabbed.grab.ungrab(PopupUngrabStrategy::All);

    grabbed
        .menus
        .shell
        .client
        .keyboard_focus(Some(grabbed.menus.window.surface));

    assert_eq!(grabbed.keyboard_focus(), Some(grabbed.menus.root()));
    assert!(!grabbed.keyboard_grabbed());
}

#[test]
fn the_pointer_keeps_its_focus_on_the_client_of_the_popup_and_loses_it_elsewhere() {
    let mut grabbed = Grabbed::new();

    grabbed
        .menus
        .shell
        .client
        .pointer_moves(grabbed.popup.surface, 3.0, 3.0);
    assert_eq!(grabbed.pointer_focus(), Some(grabbed.popup_surface()));

    grabbed.menus.shell.client.pointer_leaves();
    assert_eq!(grabbed.pointer_focus(), None);
    assert!(grabbed.pointer_grabbed());
}

#[test]
fn a_pointer_grab_whose_popups_are_gone_ends_with_the_next_motion() {
    let mut grabbed = Grabbed::new();
    grabbed.grab.ungrab(PopupUngrabStrategy::All);

    grabbed
        .menus
        .shell
        .client
        .pointer_moves(grabbed.popup.surface, 3.0, 3.0);

    assert!(!grabbed.pointer_grabbed());
}

#[test]
fn a_click_on_the_client_of_the_popup_leaves_the_popup_and_its_grabs_alone() {
    let mut grabbed = Grabbed::new();
    grabbed
        .menus
        .shell
        .client
        .pointer_moves(grabbed.popup.surface, 3.0, 3.0);
    grabbed.menus.shell.client.messages();

    grabbed.menus.shell.client.pointer_button(true, 7);

    assert!(grabbed.pointer_grabbed());
    assert!(grabbed.keyboard_grabbed());
    assert_eq!(grabbed.menus.events(grabbed.popup), vec![]);
}

#[test]
fn a_click_outside_dismisses_the_popup_and_ends_the_grabs_of_the_pointer_and_the_keyboard() {
    let mut grabbed = Grabbed::new();
    grabbed.menus.shell.client.press_key(KEY_A, true, 9);
    grabbed.menus.shell.client.messages();
    assert_eq!(grabbed.pointer_focus(), None);

    grabbed.menus.shell.client.pointer_button(true, 7);

    assert_eq!(grabbed.menus.events(grabbed.popup), vec![(POPUP_DONE, vec![])]);
    assert!(!grabbed.pointer_grabbed());
    assert!(!grabbed.keyboard_grabbed());
    assert_eq!(grabbed.keyboard_focus(), Some(grabbed.menus.root()));
}

#[test]
fn a_click_after_the_grab_ended_ends_the_pointer_grab_and_goes_through() {
    let mut grabbed = Grabbed::new();
    grabbed
        .menus
        .shell
        .client
        .pointer_moves(grabbed.popup.surface, 3.0, 3.0);
    grabbed.grab.ungrab(PopupUngrabStrategy::All);

    grabbed.menus.shell.client.pointer_button(true, 7);

    assert!(!grabbed.pointer_grabbed());
}

#[test]
fn a_release_of_a_button_does_not_dismiss_the_popup() {
    let mut grabbed = Grabbed::new();
    grabbed.menus.shell.client.pointer_leaves();
    grabbed.menus.shell.client.messages();

    grabbed.menus.shell.client.pointer_button(false, 7);

    assert_eq!(grabbed.menus.events(grabbed.popup), vec![]);
    assert!(grabbed.pointer_grabbed());
}
