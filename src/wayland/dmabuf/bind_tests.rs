// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of a client that binds `zwp_linux_dmabuf_v1` through the registry, the way a real one does

use std::os::fd::AsFd;

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};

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
fn a_plane_with_a_modifier_that_has_a_high_part_makes_a_buffer_of_that_modifier() {
    let mut client = bound_with_a_vendor_modifier(3);
    client.messages();
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);
    let file = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, 256 * 64).unwrap();

    client.send_with_fds(PARAMS, PARAMS_ADD, &[0, 0, 256, 0x0100_0000, 1], &[file.as_fd()]);
    client.send(PARAMS, PARAMS_CREATE_IMMED, &[BUFFER, 64, 64, XRGB8888, 0]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(client.state().imported_dmabufs, 1);
}

#[test]
fn a_client_can_destroy_the_params_it_asked_for() {
    let mut client = bound_at(3);
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);

    client.send(PARAMS, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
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

#[test]
fn a_buffer_made_through_the_real_objects_is_imported_and_its_destruction_is_reported() {
    let mut client = bound_at(3);
    client.messages();
    client.send(DMABUF, CREATE_PARAMS, &[PARAMS]);
    let file = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, 256 * 64).unwrap();
    client.send_with_fds(PARAMS, PARAMS_ADD, &[0, 0, 256, 0, 0], &[file.as_fd()]);
    client.send(PARAMS, PARAMS_CREATE_IMMED, &[BUFFER, 64, 64, ARGB8888, 0]);
    assert_eq!(client.protocol_error(), None);
    assert_eq!(client.state().imported_dmabufs, 1);
    assert_eq!(client.state().destroyed_buffers, 0);

    client.send(BUFFER, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(client.state().destroyed_buffers, 1);
}

#[test]
fn a_default_feedback_is_sent_at_once_and_forgotten_when_the_client_destroys_it() {
    let (mut client, state, global) = bound_with_feedback();
    client.messages();

    client.send(DMABUF, GET_DEFAULT_FEEDBACK, &[FEEDBACK]);

    let events = events_of(&mut client, FEEDBACK);
    assert!(
        events.iter().any(|(opcode, _)| *opcode == FEEDBACK_DONE),
        "{events:?}"
    );
    let known = || {
        state.globals[&global.id]
            .known_default_feedbacks
            .lock()
            .unwrap()
            .len()
    };
    assert_eq!(known(), 1);

    client.send(FEEDBACK, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(known(), 0);
}

#[test]
fn a_surface_feedback_is_sent_at_once_and_forgotten_when_the_client_destroys_it() {
    let (mut client, _state, _global) = bound_with_feedback();
    let surface = client.surface();
    client.messages();

    client.send(
        DMABUF,
        GET_SURFACE_FEEDBACK,
        &[FEEDBACK, RawClient::id_of(&surface)],
    );

    assert!(
        events_of(&mut client, FEEDBACK)
            .iter()
            .any(|(opcode, _)| *opcode == FEEDBACK_DONE)
    );
    let instances = || {
        compositor::with_states(&surface, |states| {
            let state = states.data_map.get::<SurfaceDmabufFeedbackState>().unwrap();
            let inner = state.inner.lock().unwrap();
            inner.known_instances.len()
        })
    };
    assert_eq!(instances(), 1);

    client.send(FEEDBACK, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(instances(), 0);
}
