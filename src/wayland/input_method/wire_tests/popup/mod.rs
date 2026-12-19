// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The popup surface of the input method

mod surface;

use wayland_protocols_misc::zwp_input_method_v2::server::zwp_input_popup_surface_v2::ZwpInputPopupSurfaceV2;
use wayland_server::protocol::wl_surface::WlSurface;

use super::*;
use crate::{
    utils::{Logical, Rectangle},
    wayland::{
        fuzz::{PopupCall, PopupSeen, parent_geometry},
        input_method::PopupSurface,
    },
};

const POPUP_DESTROY: u16 = 0;
const POPUP_TEXT_INPUT_RECTANGLE: u16 = 0;
const GET_SUBSURFACE: u16 = 1;

fn rectangle(x: i32, y: i32, width: i32, height: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (width, height).into())
}

impl Composing {
    /// A popup on a new surface; returns the popup and the surface
    fn popup(&mut self) -> (u32, u32) {
        let surface = self.client.new_surface();
        (self.popup_on(surface), surface)
    }

    fn popup_on(&mut self, surface: u32) -> u32 {
        let popup = self
            .client
            .make(self.input_method, IM_GET_INPUT_POPUP_SURFACE, &[], &[surface]);
        self.client.messages();
        popup
    }

    fn cursor_rectangle(&mut self, x: i32, y: i32, width: i32, height: i32) {
        let words = [x, y, width, height].map(|number| number as u32);
        self.client.send(self.text_input, SET_CURSOR_RECTANGLE, &words);
        self.commit_text_input();
        self.client.messages();
    }

    fn seen(&self, surface: u32, parent: bool, cursor_area: Rectangle<i32, Logical>) -> PopupSeen {
        PopupSeen {
            surface,
            parent: parent.then_some((self.surface, parent_geometry())),
            cursor_area,
        }
    }
}

#[test]
fn a_popup_made_while_the_input_method_is_active_is_shown_over_the_focus() {
    let mut composing = Composing::new();
    composing.activate();

    let (_, surface) = composing.popup();

    assert_eq!(
        composing.client.popup_calls(),
        vec![PopupCall::New(composing.seen(
            surface,
            true,
            Rectangle::default()
        ))]
    );
}

#[test]
fn a_popup_made_before_the_input_method_is_active_is_shown_when_it_activates() {
    let mut composing = Composing::new();
    let (_, surface) = composing.popup();
    assert_eq!(composing.client.popup_calls(), vec![]);

    composing.activate();

    assert_eq!(
        composing.client.popup_calls().last(),
        Some(&PopupCall::New(composing.seen(
            surface,
            true,
            Rectangle::default()
        )))
    );
}

#[test]
fn deactivating_the_input_method_dismisses_the_popup_and_activating_shows_it_again() {
    let mut composing = Composing::new();
    composing.activate();
    let (_, surface) = composing.popup();

    composing.client.send(composing.text_input, DISABLE, &[]);
    composing.commit_text_input();
    composing.client.messages();
    assert_eq!(
        composing.client.popup_calls().last(),
        Some(&PopupCall::Dismissed(composing.seen(
            surface,
            true,
            Rectangle::default()
        )))
    );
    let before = composing.client.popup_calls().len();

    composing.activate();

    let calls = composing.client.popup_calls();
    assert_eq!(
        calls.last(),
        Some(&PopupCall::New(composing.seen(
            surface,
            true,
            Rectangle::default()
        )))
    );
    assert!(calls.len() > before);
}

#[test]
fn an_input_method_that_leaves_dismisses_its_popup() {
    let mut composing = Composing::new();
    composing.activate();
    let (_, surface) = composing.popup();

    composing.client.send(composing.input_method, IM_DESTROY, &[]);
    composing.client.messages();

    assert_eq!(
        composing.client.popup_calls().last(),
        Some(&PopupCall::Dismissed(composing.seen(
            surface,
            true,
            Rectangle::default()
        )))
    );
}

#[test]
fn a_popup_that_was_never_shown_is_not_dismissed_when_the_input_method_leaves() {
    let mut composing = Composing::new();
    composing.popup();

    composing.client.send(composing.input_method, IM_DESTROY, &[]);
    composing.client.messages();

    assert_eq!(composing.client.popup_calls(), vec![]);
}

#[test]
fn the_cursor_rectangle_of_the_text_input_moves_the_popup() {
    let mut composing = Composing::new();
    composing.activate();
    let (_, surface) = composing.popup();

    composing.cursor_rectangle(5, 6, 7, 8);

    assert_eq!(
        composing.client.popup_calls().last(),
        Some(&PopupCall::Repositioned(composing.seen(
            surface,
            true,
            rectangle(5, 6, 7, 8)
        )))
    );
}

#[test]
fn the_popup_is_told_where_the_cursor_is() {
    let mut composing = Composing::new();
    composing.activate();
    let (popup, _) = composing.popup();

    composing
        .client
        .send(composing.text_input, SET_CURSOR_RECTANGLE, &[5, 6, 7, 8]);
    composing.commit_text_input();

    assert_eq!(
        composing.events(popup),
        vec![(POPUP_TEXT_INPUT_RECTANGLE, vec![5, 6, 7, 8])]
    );
}

#[test]
fn a_cursor_rectangle_with_no_area_or_a_negative_size_is_ignored() {
    for (width, height) in [(0, 0), (-1, 5), (5, -1)] {
        let mut composing = Composing::new();
        composing.activate();
        let (popup, _) = composing.popup();
        let calls = composing.client.popup_calls().len();

        composing.cursor_rectangle(1, 2, width, height);

        assert_eq!(composing.client.popup_calls().len(), calls, "{width}x{height}");
        assert_eq!(composing.events(popup), vec![]);
    }
}

#[test]
fn a_popup_starts_where_the_cursor_was_last_set() {
    let mut composing = Composing::new();
    composing.activate();
    composing.cursor_rectangle(5, 6, 7, 8);

    let (_, surface) = composing.popup();

    assert_eq!(
        composing.client.popup_calls(),
        vec![PopupCall::New(composing.seen(
            surface,
            true,
            rectangle(5, 6, 7, 8)
        ))]
    );
}

#[test]
fn a_surface_with_another_role_cannot_be_a_popup() {
    let mut composing = Composing::new();
    let (surface, parent) = (composing.client.new_surface(), composing.client.new_surface());
    let subcompositor = composing.client.objects_of("wl_subcompositor")[0];
    composing
        .client
        .make(subcompositor, GET_SUBSURFACE, &[], &[surface, parent]);

    composing.client.make(
        composing.input_method,
        IM_GET_INPUT_POPUP_SURFACE,
        &[],
        &[surface],
    );

    assert_eq!(
        composing.client.protocol_error(),
        Some((composing.input_method, 0))
    );
}

#[test]
fn a_surface_that_is_a_popup_can_be_one_again() {
    let mut composing = Composing::new();
    let (_, surface) = composing.popup();

    composing.popup_on(surface);

    assert!(composing.client.protocol_error().is_none());
}

#[test]
fn an_input_method_that_is_not_the_active_one_gets_popups_that_are_never_shown() {
    let mut composing = Composing::new();
    composing.activate();
    let second = composing.another_input_method();
    let surface = composing.client.new_surface();

    composing
        .client
        .make(second, IM_GET_INPUT_POPUP_SURFACE, &[], &[surface]);
    composing.client.messages();

    assert!(composing.client.protocol_error().is_none());
    assert_eq!(composing.client.objects_of("zwp_input_popup_surface_v2").len(), 1);
    assert_eq!(composing.client.popup_calls(), vec![]);
}
