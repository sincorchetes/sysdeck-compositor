// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `xdg_activation_v1` through a fake client: tokens that clients make, and what they ask with them

use crate::wayland::{
    fuzz::{ActivationCall, client::FuzzClient},
    wire::{events_in, string_of, string_words},
};

const GET_ACTIVATION_TOKEN: u16 = 1;
const ACTIVATE: u16 = 2;
const SET_SERIAL: u16 = 0;
const SET_APP_ID: u16 = 1;
const SET_SURFACE: u16 = 2;
const COMMIT: u16 = 3;
const TOKEN_DESTROY: u16 = 4;
const DONE: u16 = 0;
const ALREADY_USED: u32 = 0;

/// A client with the activation global
struct Activation {
    client: FuzzClient,
    manager: u32,
}

impl Activation {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("xdg_activation_v1")[0];
        client.messages();
        Self { client, manager }
    }

    fn token(&mut self) -> u32 {
        self.client.make(self.manager, GET_ACTIVATION_TOKEN, &[], &[])
    }

    /// Commits a token and gives the text the client was told
    fn commit(&mut self, token: u32) -> String {
        self.client.send(token, COMMIT, &[]);
        let events = events_in(&self.client.messages(), token);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, DONE);
        string_of(&events[0].1)
    }

    fn activate(&mut self, token: &str, surface: u32) {
        let mut words = string_words(token);
        words.push(surface);
        self.client.send(self.manager, ACTIVATE, &words);
        self.client.messages();
    }
}

#[test]
fn a_token_that_is_committed_is_told_to_the_client_and_kept() {
    let mut activation = Activation::new();
    let token = activation.token();

    let text = activation.commit(token);

    assert_eq!(text.len(), 32);
    assert_eq!(activation.client.known_tokens(), vec![text]);
}

#[test]
fn the_compositor_is_told_what_the_client_put_in_the_token() {
    let mut activation = Activation::new();
    let seat = activation.client.objects_of("wl_seat")[0];
    let surface = activation.client.new_surface();
    let token = activation.token();
    let mut app_id = string_words("org.example.App");
    activation.client.send(token, SET_APP_ID, &app_id);
    app_id.clear();
    activation.client.send(token, SET_SERIAL, &[77, seat]);
    activation.client.send(token, SET_SURFACE, &[surface]);

    activation.commit(token);

    assert_eq!(
        activation.client.activation_calls(),
        vec![ActivationCall::TokenCreated {
            app_id: Some("org.example.App".into()),
            serial: Some(77),
            has_surface: true,
            from_a_client: true,
        }]
    );
}

#[test]
fn a_token_with_nothing_in_it_is_told_empty() {
    let mut activation = Activation::new();
    let token = activation.token();

    activation.commit(token);

    assert_eq!(
        activation.client.activation_calls(),
        vec![ActivationCall::TokenCreated {
            app_id: None,
            serial: None,
            has_surface: false,
            from_a_client: true,
        }]
    );
}

#[test]
fn a_token_that_was_committed_cannot_be_changed_or_committed_again() {
    for opcode in [SET_APP_ID, SET_SERIAL, SET_SURFACE, COMMIT] {
        let mut activation = Activation::new();
        let seat = activation.client.objects_of("wl_seat")[0];
        let surface = activation.client.new_surface();
        let token = activation.token();
        activation.commit(token);

        match opcode {
            SET_APP_ID => activation.client.send(token, opcode, &string_words("app")),
            SET_SERIAL => activation.client.send(token, opcode, &[1, seat]),
            SET_SURFACE => activation.client.send(token, opcode, &[surface]),
            _ => activation.client.send(token, opcode, &[]),
        }

        assert_eq!(
            activation.client.protocol_error(),
            Some((token, ALREADY_USED)),
            "{opcode}"
        );
    }
}

#[test]
fn a_surface_is_activated_with_a_token_that_is_known() {
    let mut activation = Activation::new();
    let surface = activation.client.new_surface();
    let token = activation.token();
    let text = activation.commit(token);

    activation.activate(&text, surface);
    activation.activate(&text, surface);

    let activated = ActivationCall::Activated(text);
    let calls = activation.client.activation_calls();
    assert_eq!(calls.iter().filter(|call| **call == activated).count(), 2);
}

#[test]
fn a_token_nobody_made_activates_nothing() {
    let mut activation = Activation::new();
    let surface = activation.client.new_surface();

    activation.activate("not-a-token", surface);

    assert_eq!(activation.client.activation_calls(), vec![]);
    assert_eq!(activation.client.protocol_error(), None);
}

#[test]
fn a_token_the_compositor_refuses_is_not_kept_and_activates_nothing() {
    let mut activation = Activation::new();
    activation.client.reject_tokens();
    let surface = activation.client.new_surface();
    let token = activation.token();

    let text = activation.commit(token);
    activation.activate(&text, surface);

    assert!(activation.client.known_tokens().is_empty());
    assert!(
        !activation
            .client
            .activation_calls()
            .contains(&ActivationCall::Activated(text))
    );
}

#[test]
fn the_compositor_makes_tokens_of_its_own_and_forgets_them() {
    let mut activation = Activation::new();
    let surface = activation.client.new_surface();
    let token = activation.client.make_external_token("from.the.compositor");

    assert_eq!(activation.client.known_tokens(), vec![token.clone()]);
    assert_eq!(
        activation.client.token_app_id(&token),
        Some(Some("from.the.compositor".into()))
    );
    activation.activate(&token, surface);
    assert_eq!(
        activation.client.activation_calls(),
        vec![ActivationCall::Activated(token.clone())]
    );

    assert!(activation.client.remove_token(&token));
    assert!(!activation.client.remove_token(&token));
    assert!(activation.client.known_tokens().is_empty());
    assert_eq!(activation.client.token_app_id(&token), None);
}

#[test]
fn the_compositor_keeps_only_the_tokens_it_chooses() {
    let mut activation = Activation::new();
    let keep = activation.client.make_external_token("keep");
    activation.client.make_external_token("drop");

    activation.client.retain_tokens_of("keep");

    assert_eq!(activation.client.known_tokens(), vec![keep]);
}

#[test]
fn the_token_and_the_manager_can_be_destroyed() {
    let mut activation = Activation::new();
    let token = activation.token();
    activation.commit(token);

    activation.client.send(token, TOKEN_DESTROY, &[]);
    activation.client.send(activation.manager, 0, &[]);
    activation.client.messages();

    assert_eq!(activation.client.protocol_error(), None);
    assert_eq!(
        activation.client.known_tokens().len(),
        1,
        "the token outlives its object"
    );
}
