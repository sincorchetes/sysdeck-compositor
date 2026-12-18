// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_text_input_v3` through a fake client, with the compositor acting as the input method

use wayland_protocols::wp::text_input::zv3::server::zwp_text_input_v3::ContentPurpose;

mod later;

use crate::wayland::{
    fuzz::{TextCall, client::FuzzClient},
    wire::{events_in, string_words},
};

pub(super) const MANAGER_DESTROY: u16 = 0;
pub(super) const GET_TEXT_INPUT: u16 = 1;
pub(super) const DESTROY: u16 = 0;
pub(super) const ENABLE: u16 = 1;
pub(super) const DISABLE: u16 = 2;
pub(super) const SET_SURROUNDING_TEXT: u16 = 3;
pub(super) const SET_CONTENT_TYPE: u16 = 5;
pub(super) const SET_CURSOR_RECTANGLE: u16 = 6;
pub(super) const COMMIT: u16 = 7;
pub(super) const ENTER: u16 = 0;
pub(super) const LEAVE: u16 = 1;
pub(super) const DONE: u16 = 5;
pub(super) const HINT_SPELLCHECK: u32 = 0x2;
pub(super) const PURPOSE_EMAIL: u32 = 6;

/// A client with a text input, a surface that has the text input focus and a compositor that is the input method
pub(super) struct Typing {
    pub(super) client: FuzzClient,
    pub(super) manager: u32,
    pub(super) text_input: u32,
    pub(super) surface: u32,
}

impl Typing {
    /// Without the compositor as input method yet
    pub(super) fn bare() -> Self {
        let mut client = FuzzClient::new();
        let seat = client.objects_of("wl_seat")[0];
        let manager = client.objects_of("zwp_text_input_manager_v3")[0];
        let text_input = client.make(manager, GET_TEXT_INPUT, &[], &[seat]);
        let surface = client.new_surface();
        client.text_focus(Some(surface));
        client.messages();
        Self {
            client,
            manager,
            text_input,
            surface,
        }
    }

    pub(super) fn new() -> Self {
        let mut typing = Self::bare();
        typing.client.compositor_is_the_input_method(true);
        typing.client.messages();
        typing
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    pub(super) fn enable_and_commit(&mut self) {
        self.client.send(self.text_input, ENABLE, &[]);
        self.client.send(self.text_input, COMMIT, &[]);
        self.client.messages();
    }
}

#[test]
fn the_compositor_as_the_input_method_makes_the_text_input_enter_and_leave() {
    let mut typing = Typing::bare();

    typing.client.compositor_is_the_input_method(true);
    assert!(typing.client.compositor_input_method());
    assert_eq!(
        typing.events(typing.text_input),
        vec![(ENTER, vec![typing.surface])]
    );

    typing.client.compositor_is_the_input_method(true);
    assert_eq!(typing.events(typing.text_input), vec![]);

    typing.client.compositor_is_the_input_method(false);
    assert!(!typing.client.compositor_input_method());
    assert_eq!(
        typing.events(typing.text_input),
        vec![(LEAVE, vec![typing.surface])]
    );

    typing.client.compositor_is_the_input_method(false);
    assert_eq!(typing.events(typing.text_input), vec![]);
}

#[test]
fn requests_with_no_input_method_are_discarded() {
    let mut typing = Typing::bare();

    typing.enable_and_commit();

    assert_eq!(typing.client.text_calls(), vec![]);
}

#[test]
fn requests_of_a_client_that_does_not_have_the_focus_are_discarded() {
    let mut typing = Typing::new();
    typing.client.text_focus(None);

    typing.enable_and_commit();

    assert_eq!(typing.client.text_calls(), vec![]);
}

#[test]
fn enabling_and_committing_activates_and_disabling_deactivates() {
    let mut typing = Typing::new();

    typing.enable_and_commit();
    assert_eq!(typing.client.text_calls(), vec![TextCall::Activated(None)]);
    assert_eq!(typing.client.text_inputs_of_focus(), (1, 1));

    typing.client.send(typing.text_input, DISABLE, &[]);
    typing.client.send(typing.text_input, COMMIT, &[]);
    typing.client.messages();
    assert_eq!(
        typing.client.text_calls(),
        vec![TextCall::Activated(None), TextCall::Deactivated]
    );
    assert_eq!(typing.client.text_inputs_of_focus(), (1, 0));
}

#[test]
fn nothing_takes_effect_before_the_commit() {
    let mut typing = Typing::new();

    typing.client.send(typing.text_input, ENABLE, &[]);
    typing.client.messages();

    assert_eq!(typing.client.text_calls(), vec![]);
}

#[test]
fn the_content_type_is_told_to_the_compositor_and_unknown_values_are_tamed() {
    let mut typing = Typing::new();
    typing.client.send(
        typing.text_input,
        SET_CONTENT_TYPE,
        &[HINT_SPELLCHECK | 0x8000_0000, PURPOSE_EMAIL],
    );

    typing.enable_and_commit();

    assert_eq!(
        typing.client.text_calls(),
        vec![TextCall::Activated(Some((
            HINT_SPELLCHECK,
            ContentPurpose::Email
        )))]
    );
}

#[test]
fn a_content_purpose_from_the_future_is_taken_as_normal() {
    let mut typing = Typing::new();
    typing.client.send(typing.text_input, SET_CONTENT_TYPE, &[0, 999]);

    typing.enable_and_commit();

    assert_eq!(
        typing.client.text_calls(),
        vec![TextCall::Activated(Some((0, ContentPurpose::Normal)))]
    );
}

#[test]
fn a_commit_before_enabling_is_discarded_and_after_it_is_not() {
    let mut typing = Typing::new();
    typing.client.send(typing.text_input, COMMIT, &[]);
    typing.client.messages();
    assert_eq!(typing.client.text_calls(), vec![]);

    typing.enable_and_commit();
    typing.client.send(typing.text_input, COMMIT, &[]);
    typing.client.messages();

    assert_eq!(typing.client.text_calls(), vec![TextCall::Activated(None)]);
    assert_eq!(typing.client.text_inputs_of_focus(), (1, 1));
}

#[test]
fn a_second_text_input_cannot_take_over_while_one_is_active() {
    let mut typing = Typing::new();
    let seat = typing.client.objects_of("wl_seat")[0];
    let second = typing.client.make(typing.manager, GET_TEXT_INPUT, &[], &[seat]);
    typing.enable_and_commit();

    typing.client.send(second, ENABLE, &[]);
    typing.client.send(second, COMMIT, &[]);
    typing.client.messages();

    assert_eq!(typing.client.text_calls(), vec![TextCall::Activated(None)]);
    assert_eq!(typing.client.text_inputs_of_focus(), (2, 1));
}

#[test]
fn the_other_requests_are_taken_without_a_fuss() {
    let mut typing = Typing::new();
    let mut words = string_words("hello");
    words.extend([2, 2]);
    typing
        .client
        .send(typing.text_input, SET_SURROUNDING_TEXT, &words);
    typing
        .client
        .send(typing.text_input, SET_CURSOR_RECTANGLE, &[1, 2, 3, 4]);
    typing.enable_and_commit();

    assert_eq!(typing.client.protocol_error(), None);
}

#[test]
fn the_manager_can_be_destroyed() {
    let mut typing = Typing::new();

    typing.client.send(typing.manager, MANAGER_DESTROY, &[]);
    typing.client.messages();

    assert_eq!(typing.client.protocol_error(), None);
}
