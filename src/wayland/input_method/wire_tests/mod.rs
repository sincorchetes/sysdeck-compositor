// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_input_method_v2` through a fake client that is also the text input of the focus

mod commands;
mod grab;
mod popup;
mod session;

use crate::wayland::{
    fuzz::client::FuzzClient,
    wire::{events_in, string_words},
};

const GET_INPUT_METHOD: u16 = 0;
const MANAGER_DESTROY: u16 = 1;
const GET_TEXT_INPUT: u16 = 1;

// requests of the text input
const ENABLE: u16 = 1;
const DISABLE: u16 = 2;
const SET_SURROUNDING_TEXT: u16 = 3;
const SET_TEXT_CHANGE_CAUSE: u16 = 4;
const SET_CONTENT_TYPE: u16 = 5;
const SET_CURSOR_RECTANGLE: u16 = 6;
const TEXT_INPUT_COMMIT: u16 = 7;

// events of the text input
const ENTER: u16 = 0;
const LEAVE: u16 = 1;
const PREEDIT_STRING: u16 = 2;
const COMMIT_STRING: u16 = 3;
const DELETE_SURROUNDING_TEXT: u16 = 4;
const TEXT_INPUT_DONE: u16 = 5;

// requests of the input method
const IM_COMMIT_STRING: u16 = 0;
const IM_SET_PREEDIT_STRING: u16 = 1;
const IM_DELETE_SURROUNDING_TEXT: u16 = 2;
const IM_COMMIT: u16 = 3;
const IM_GET_INPUT_POPUP_SURFACE: u16 = 4;
const IM_GRAB_KEYBOARD: u16 = 5;
const IM_DESTROY: u16 = 6;

// events of the input method
const ACTIVATE: u16 = 0;
const DEACTIVATE: u16 = 1;
const SURROUNDING_TEXT: u16 = 2;
const TEXT_CHANGE_CAUSE: u16 = 3;
const CONTENT_TYPE: u16 = 4;
const DONE: u16 = 5;
const UNAVAILABLE: u16 = 6;

const PURPOSE_EMAIL: u32 = 6;
const HINT_SPELLCHECK: u32 = 0x2;

/// A client that has a text input with the focus, and asks to be the input method of the seat
struct Composing {
    client: FuzzClient,
    seat: u32,
    manager: u32,
    text_input: u32,
    surface: u32,
    /// The input method of the client
    input_method: u32,
}

impl Composing {
    /// With a text input that has the focus, and no input method yet
    fn without_input_method() -> Self {
        let mut client = FuzzClient::new();
        let seat = client.objects_of("wl_seat")[0];
        let manager = client.objects_of("zwp_input_method_manager_v2")[0];
        let text_manager = client.objects_of("zwp_text_input_manager_v3")[0];
        let text_input = client.make(text_manager, GET_TEXT_INPUT, &[], &[seat]);
        let surface = client.new_surface();
        client.text_focus(Some(surface));
        client.messages();
        Self {
            client,
            seat,
            manager,
            text_input,
            surface,
            input_method: 0,
        }
    }

    fn new() -> Self {
        let mut composing = Self::without_input_method();
        composing.input_method = composing.another_input_method();
        composing.client.messages();
        composing
    }

    /// Asks for an input method of the seat; the compositor may make it unavailable
    fn another_input_method(&mut self) -> u32 {
        self.client
            .make(self.manager, GET_INPUT_METHOD, &[self.seat], &[])
    }

    /// The events of `object` since the last call
    fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    fn text(&mut self, opcode: u16, text: &str, numbers: &[u32]) {
        let words = [string_words(text), numbers.to_vec()].concat();
        self.client.send(self.text_input, opcode, &words);
    }

    fn commit_text_input(&mut self) {
        self.client.send(self.text_input, TEXT_INPUT_COMMIT, &[]);
    }

    /// The text input is enabled and committed, so the input method is active
    fn activate(&mut self) {
        self.client.send(self.text_input, ENABLE, &[]);
        self.commit_text_input();
        self.client.messages();
    }
}
