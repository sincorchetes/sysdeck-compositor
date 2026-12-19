// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the input method asks of the active text input

use super::*;

#[test]
fn what_the_input_method_composes_reaches_the_active_text_input() {
    let mut composing = Composing::new();
    composing.activate();

    composing
        .client
        .send(composing.input_method, IM_COMMIT_STRING, &string_words("ñu"));
    let preedit = [string_words("pre"), vec![1, 2]].concat();
    composing
        .client
        .send(composing.input_method, IM_SET_PREEDIT_STRING, &preedit);
    composing
        .client
        .send(composing.input_method, IM_DELETE_SURROUNDING_TEXT, &[3, 4]);

    assert_eq!(
        composing.events(composing.text_input),
        vec![
            (COMMIT_STRING, string_words("ñu")),
            (PREEDIT_STRING, preedit),
            (DELETE_SURROUNDING_TEXT, vec![3, 4]),
        ]
    );
}

#[test]
fn with_no_active_text_input_the_input_method_has_nobody_to_talk_to() {
    let mut composing = Composing::new();

    composing
        .client
        .send(composing.input_method, IM_COMMIT_STRING, &string_words("x"));
    composing.client.send(
        composing.input_method,
        IM_SET_PREEDIT_STRING,
        &[string_words("y"), vec![0, 0]].concat(),
    );
    composing
        .client
        .send(composing.input_method, IM_DELETE_SURROUNDING_TEXT, &[1, 1]);
    composing.client.send(composing.input_method, IM_COMMIT, &[0]);

    assert_eq!(composing.events(composing.text_input), vec![]);
    assert!(composing.client.protocol_error().is_none());
}

#[test]
fn the_text_input_is_told_it_is_done_with_its_own_serial_when_the_input_method_is_in_sync() {
    let mut composing = Composing::new();
    composing.activate();

    // the input method has been told `done` once
    composing.client.send(composing.input_method, IM_COMMIT, &[1]);

    assert_eq!(
        composing.events(composing.text_input),
        vec![(TEXT_INPUT_DONE, vec![1])]
    );
}

#[test]
fn a_commit_with_a_serial_the_input_method_did_not_have_makes_the_text_input_discard() {
    let mut composing = Composing::new();
    composing.activate();

    for serial in [0, 2, u32::MAX] {
        composing
            .client
            .send(composing.input_method, IM_COMMIT, &[serial]);
        assert_eq!(
            composing.events(composing.text_input),
            vec![(TEXT_INPUT_DONE, vec![0])],
            "{serial}"
        );
    }
}

#[test]
fn every_done_of_the_input_method_moves_the_serial_it_must_answer_with() {
    let mut composing = Composing::new();
    composing.activate();
    composing.commit_text_input();
    composing.client.messages();

    composing.client.send(composing.input_method, IM_COMMIT, &[1]);
    assert_eq!(
        composing.events(composing.text_input),
        vec![(TEXT_INPUT_DONE, vec![0])]
    );
    composing.client.send(composing.input_method, IM_COMMIT, &[2]);
    assert_eq!(
        composing.events(composing.text_input),
        vec![(TEXT_INPUT_DONE, vec![2])]
    );
}
