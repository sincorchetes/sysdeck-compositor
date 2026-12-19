// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Which input method is the one of the seat, and what it is told about the text input

use super::*;
use crate::wayland::wire::string_of;

#[test]
fn an_input_method_makes_the_text_input_of_the_focus_enter() {
    let mut composing = Composing::without_input_method();
    assert!(!composing.client.input_method().has_instance());

    composing.input_method = composing.another_input_method();

    assert_eq!(
        composing.events(composing.text_input),
        vec![(ENTER, vec![composing.surface])]
    );
    assert!(composing.client.input_method().has_instance());
    assert_eq!(
        composing.client.input_method().client().map(|client| client.id()),
        Some(composing.client.server_client().id())
    );
}

#[test]
fn enabling_the_text_input_activates_the_input_method_with_what_it_set() {
    let mut composing = Composing::new();
    composing.text(SET_SURROUNDING_TEXT, "héllo", &[2, 3]);
    composing
        .client
        .send(composing.text_input, SET_TEXT_CHANGE_CAUSE, &[0]);
    composing.client.send(
        composing.text_input,
        SET_CONTENT_TYPE,
        &[HINT_SPELLCHECK, PURPOSE_EMAIL],
    );
    composing.client.send(composing.text_input, ENABLE, &[]);
    composing.commit_text_input();

    let events = composing.events(composing.input_method);

    let opcodes: Vec<u16> = events.iter().map(|(opcode, _)| *opcode).collect();
    assert_eq!(
        opcodes,
        [ACTIVATE, SURROUNDING_TEXT, TEXT_CHANGE_CAUSE, CONTENT_TYPE, DONE]
    );
    assert_eq!(string_of(&events[1].1), "héllo");
    assert_eq!(events[1].1[events[1].1.len() - 2..], [2, 3]);
    assert_eq!(events[2].1, [0]);
    assert_eq!(events[3].1, [HINT_SPELLCHECK, PURPOSE_EMAIL]);
}

#[test]
fn a_commit_that_changes_nothing_but_the_text_only_sends_the_text() {
    let mut composing = Composing::new();
    composing.activate();

    composing.text(SET_SURROUNDING_TEXT, "abc", &[1, 1]);
    composing.commit_text_input();

    let opcodes: Vec<u16> = composing
        .events(composing.input_method)
        .iter()
        .map(|(opcode, _)| *opcode)
        .collect();
    assert_eq!(opcodes, [SURROUNDING_TEXT, DONE]);
}

#[test]
fn disabling_the_text_input_deactivates_the_input_method() {
    let mut composing = Composing::new();
    composing.activate();

    composing.client.send(composing.text_input, DISABLE, &[]);
    composing.commit_text_input();

    assert_eq!(
        composing.events(composing.input_method),
        vec![(DEACTIVATE, vec![]), (DONE, vec![])]
    );
}

#[test]
fn a_second_input_method_is_unavailable_and_changes_nothing() {
    let mut composing = Composing::new();
    composing.activate();
    let second = composing.another_input_method();
    assert_eq!(composing.events(second), vec![(UNAVAILABLE, vec![])]);

    composing
        .client
        .send(second, IM_COMMIT_STRING, &string_words("lost"));
    composing.client.send(second, IM_COMMIT, &[0]);
    composing.client.send(second, IM_DESTROY, &[]);
    let wire = composing.client.messages();

    assert_eq!(events_in(&wire, composing.text_input), vec![]);
    assert!(composing.client.input_method().has_instance());
    assert!(composing.client.protocol_error().is_none());
    composing.commit_text_input();
    assert_eq!(composing.events(composing.input_method), vec![(DONE, vec![])]);
}

#[test]
fn a_seat_without_a_keyboard_makes_the_input_method_unavailable() {
    let mut composing = Composing::without_input_method();
    composing.client.change_capability(1, false);
    composing.client.messages();

    composing.input_method = composing.another_input_method();

    assert_eq!(
        composing.events(composing.input_method),
        vec![(UNAVAILABLE, vec![])]
    );
    assert!(!composing.client.input_method().has_instance());
    composing
        .client
        .send(composing.input_method, IM_COMMIT_STRING, &string_words("x"));
    assert!(composing.client.protocol_error().is_none());
}

#[test]
fn the_active_input_method_leaving_frees_the_seat_and_the_text_input_leaves() {
    let mut composing = Composing::new();
    composing.activate();

    composing.client.send(composing.input_method, IM_DESTROY, &[]);
    assert_eq!(
        composing.events(composing.text_input),
        vec![(LEAVE, vec![composing.surface])]
    );
    assert!(!composing.client.input_method().has_instance());

    let next = composing.another_input_method();
    assert_eq!(composing.events(next), vec![]);
    assert!(composing.client.input_method().has_instance());
}

#[test]
fn an_input_method_that_was_never_active_leaving_keeps_the_seat() {
    let mut composing = Composing::new();
    let second = composing.another_input_method();
    composing.client.messages();

    composing.client.send(second, IM_DESTROY, &[]);
    composing.client.messages();

    assert!(composing.client.input_method().has_instance());
    assert_eq!(composing.events(composing.text_input), vec![]);
}

#[test]
fn destroying_the_manager_leaves_the_input_method_working() {
    let mut composing = Composing::new();
    composing.activate();

    composing.client.send(composing.manager, MANAGER_DESTROY, &[]);
    composing
        .client
        .send(composing.input_method, IM_COMMIT_STRING, &string_words("abc"));

    assert_eq!(
        composing.events(composing.text_input),
        vec![(COMMIT_STRING, string_words("abc"))]
    );
    assert!(composing.client.protocol_error().is_none());
}
