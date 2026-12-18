// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Commits, the serial and what destroying a text input does

use super::*;

#[test]
fn a_text_input_is_told_when_the_input_method_is_done_with_the_serial_of_its_commits() {
    let mut typing = Typing::new();
    typing.enable_and_commit();
    typing.client.send(typing.text_input, COMMIT, &[]);
    typing.client.messages();
    assert_eq!(typing.client.active_text_serial_or(77), 2);

    typing.client.text_input_done(false);
    typing.client.text_input_done(true);

    assert_eq!(
        typing.events(typing.text_input),
        vec![(DONE, vec![2]), (DONE, vec![0])]
    );
}

#[test]
fn with_no_active_text_input_the_default_serial_is_used_and_nothing_is_told() {
    let mut typing = Typing::new();

    assert_eq!(typing.client.active_text_serial_or(77), 77);
    typing.client.text_input_done(false);

    assert_eq!(typing.events(typing.text_input), vec![]);
}

#[test]
fn a_commit_counts_even_when_it_is_discarded() {
    let mut typing = Typing::bare();
    typing.client.send(typing.text_input, COMMIT, &[]);
    typing.client.messages();
    typing.client.compositor_is_the_input_method(true);
    typing.client.messages();
    typing.enable_and_commit();

    assert_eq!(typing.client.active_text_serial_or(77), 2);
}

#[test]
fn leaving_clears_the_active_text_input() {
    let mut typing = Typing::new();
    typing.enable_and_commit();

    typing.client.compositor_is_the_input_method(false);
    typing.client.messages();

    assert_eq!(typing.client.text_inputs_of_focus().1, 0);
}

#[test]
fn destroying_the_text_input_of_the_focus_deactivates_the_input_method() {
    let mut typing = Typing::new();
    typing.enable_and_commit();

    typing.client.send(typing.text_input, DESTROY, &[]);
    typing.client.messages();

    assert!(typing.client.text_calls().contains(&TextCall::Deactivated));
    assert_eq!(typing.client.text_inputs_of_focus().0, 0);
}

#[test]
fn destroying_one_of_two_text_inputs_of_the_focus_keeps_the_input_method() {
    let mut typing = Typing::new();
    let seat = typing.client.objects_of("wl_seat")[0];
    let second = typing.client.make(typing.manager, GET_TEXT_INPUT, &[], &[seat]);
    typing.enable_and_commit();

    typing.client.send(second, DESTROY, &[]);
    typing.client.messages();

    assert_eq!(typing.client.text_calls(), vec![TextCall::Activated(None)]);
}
