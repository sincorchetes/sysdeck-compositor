// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of a client that binds `zwp_linux_dmabuf_v1` through the registry, the way a real one does

use super::feedback_tests::*;
use super::*;
use crate::wayland::buffer::{
    raw_client::{Message, RawClient, RawState},
    raw_registry::Global,
};

// a client takes its ids one after the other, and the server refuses any other
const REGISTRY: u32 = 2;
const DMABUF: u32 = 3;
const PARAMS: u32 = 4;
const BUFFER: u32 = 5;
const FEEDBACK: u32 = 4;

const DESTROY: u16 = 0;
const CREATE_PARAMS: u16 = 1;
const GET_DEFAULT_FEEDBACK: u16 = 2;
const GET_SURFACE_FEEDBACK: u16 = 3;
const PARAMS_ADD: u16 = 1;
const PARAMS_CREATE_IMMED: u16 = 3;

const FORMAT: u16 = 0;
const MODIFIER: u16 = 1;
const FEEDBACK_DONE: u16 = 0;

const ARGB8888: u32 = 0x3432_5241;

fn dmabuf_globals(client: &mut RawClient) -> Vec<Global> {
    let globals = client.globals(REGISTRY);
    globals
        .into_iter()
        .filter(|global| global.interface == "zwp_linux_dmabuf_v1")
        .collect()
}

/// The (opcode, arguments) of the events the object got
fn events_of(client: &mut RawClient, object: u32) -> Vec<(u16, Vec<u32>)> {
    client
        .messages()
        .into_iter()
        .filter_map(|message| match message {
            Message::Event {
                object: id,
                opcode,
                args,
            } if id == object => {
                let words = args
                    .chunks(4)
                    .map(|word| u32::from_ne_bytes(word.try_into().unwrap()))
                    .collect();
                Some((opcode, words))
            }
            _ => None,
        })
        .collect()
}

/// A client that bound the first global of the fake compositor at `version`
fn bound_at(version: u32) -> RawClient {
    let mut client = RawClient::new();
    let global = dmabuf_globals(&mut client).remove(0);
    client.bind(REGISTRY, &global, version, DMABUF);
    client
}

/// The state with a global that has a default feedback, and a client that bound it at version 4
fn bound_with_feedback() -> (RawClient, DmabufState, DmabufGlobal) {
    let mut client = RawClient::new();
    let mut state = DmabufState::new();
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb()]).build().unwrap();
    let global = state.create_global_with_default_feedback::<RawState>(&client.handle(), &feedback);
    let offered = dmabuf_globals(&mut client);
    let newest = offered.last().unwrap();
    assert!(
        newest.version >= 4,
        "a global with a default feedback offers version 4 or more"
    );
    client.bind(REGISTRY, newest, 4, DMABUF);
    (client, state, global)
}

#[test]
fn a_version_1_client_gets_a_format_event_and_no_modifier_event() {
    let mut client = bound_at(1);

    let events = events_of(&mut client, DMABUF);

    assert_eq!(events, vec![(FORMAT, vec![ARGB8888])]);
}

#[test]
fn a_version_2_client_gets_a_format_event_and_no_modifier_event() {
    let mut client = bound_at(2);

    let events = events_of(&mut client, DMABUF);

    assert_eq!(events, vec![(FORMAT, vec![ARGB8888])]);
}

#[test]
fn a_version_3_client_gets_the_modifiers_of_each_format_and_no_format_event() {
    let mut client = bound_at(3);

    let events = events_of(&mut client, DMABUF);

    assert_eq!(events, vec![(MODIFIER, vec![ARGB8888, 0, 0])]);
}

#[test]
fn a_version_4_client_gets_no_format_events() {
    let (mut client, _state, _global) = bound_with_feedback();

    // nothing at all: no event, and no error either
    assert_eq!(client.messages(), vec![]);
}

const VENDOR_MODIFIER: u64 = 0x0100_0000_0000_0001;
const XRGB8888: u32 = 0x3432_5258;

/// A client that bound, at `version`, a global that offers one format with a modifier that has a high part
fn bound_with_a_vendor_modifier(version: u32) -> RawClient {
    let mut client = RawClient::new();
    let format = Format {
        code: Fourcc::Xrgb8888,
        modifier: Modifier::from(VENDOR_MODIFIER),
    };
    // in the state of the fake compositor, so that it knows the global when a buffer is imported
    let handle = client.handle();
    client
        .state_mut()
        .dmabuf
        .create_global::<RawState>(&handle, [format]);
    let global = dmabuf_globals(&mut client).pop().unwrap();
    client.bind(REGISTRY, &global, version, DMABUF);
    client
}

#[test]
fn a_version_3_client_gets_both_halves_of_a_modifier() {
    let mut client = bound_with_a_vendor_modifier(3);

    let events = events_of(&mut client, DMABUF);

    assert_eq!(events, vec![(MODIFIER, vec![XRGB8888, 0x0100_0000, 1])]);
}

#[test]
fn a_format_that_only_has_other_modifiers_is_not_sent_to_a_client_that_knows_no_modifiers() {
    let mut client = RawClient::new();
    let mut state = DmabufState::new();
    let tiled = Format {
        code: Fourcc::Xrgb8888,
        modifier: Modifier::from(0x0100_0000_0000_0001u64),
    };
    state.create_global::<RawState>(&client.handle(), [tiled]);
    let global = dmabuf_globals(&mut client).pop().unwrap();

    client.bind(REGISTRY, &global, 1, DMABUF);

    assert_eq!(events_of(&mut client, DMABUF), vec![]);
}

#[test]
fn a_format_with_the_invalid_modifier_is_sent_to_a_client_that_knows_no_modifiers() {
    let mut client = RawClient::new();
    let mut state = DmabufState::new();
    let invalid = Format {
        code: Fourcc::Xrgb8888,
        modifier: Modifier::Invalid,
    };
    state.create_global::<RawState>(&client.handle(), [invalid]);
    let global = dmabuf_globals(&mut client).pop().unwrap();

    client.bind(REGISTRY, &global, 1, DMABUF);

    let xrgb8888 = 0x3432_5258;
    assert_eq!(events_of(&mut client, DMABUF), vec![(FORMAT, vec![xrgb8888])]);
}

#[test]
fn a_global_the_filter_hides_is_not_announced_to_the_client() {
    let mut client = RawClient::new();
    let mut state = DmabufState::new();
    state.create_global_with_filter::<RawState, _>(&client.handle(), [argb()], |_| false);

    let globals = dmabuf_globals(&mut client);

    assert_eq!(globals.len(), 1, "only the global of the fake compositor");
}

#[test]
fn a_global_the_filter_allows_is_announced_to_the_client() {
    let mut client = RawClient::new();
    let mut state = DmabufState::new();
    state.create_global_with_filter::<RawState, _>(&client.handle(), [argb()], |_| true);

    let globals = dmabuf_globals(&mut client);

    assert_eq!(globals.len(), 2);
}

#[test]
fn a_client_can_destroy_the_dmabuf_object() {
    let mut client = bound_at(3);

    client.send(DMABUF, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
}

mod buffers;
mod feedback;
mod held_fds;
