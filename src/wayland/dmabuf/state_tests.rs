// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the default feedback of a global, of the feedback of a surface and of the globals

use super::feedback_tests::*;
use super::*;
use crate::wayland::buffer::raw_client::{Message, RawClient, RawState};

const GET_REGISTRY: u16 = 1;
const GLOBAL_REMOVE: u16 = 1;
const REGISTRY: u32 = 2;
const FEEDBACK_DONE: u16 = 0;

fn feedback_of(formats: impl IntoIterator<Item = Format>) -> DmabufFeedback {
    DmabufFeedbackBuilder::new(MAIN, formats).build().unwrap()
}

struct Setup {
    client: RawClient,
    state: DmabufState,
    global: DmabufGlobal,
}

impl Setup {
    fn new() -> Self {
        let client = RawClient::new();
        let mut state = DmabufState::new();
        let global =
            state.create_global_with_default_feedback::<RawState>(&client.handle(), &feedback_of([argb()]));
        Self {
            client,
            state,
            global,
        }
    }

    /// A feedback object of the client that the global knows as a default feedback
    fn known_default_feedback(&self) -> zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1 {
        let resource = new_feedback_resource(&self.client, 6, None);
        self.state.globals[&self.global.id]
            .known_default_feedbacks
            .lock()
            .unwrap()
            .push(resource.downgrade());
        resource
    }

    fn registry_removals(&mut self) -> usize {
        self.client
            .messages()
            .iter()
            .filter(|message| {
                matches!(
                    message,
                    Message::Event {
                        object: REGISTRY,
                        opcode: GLOBAL_REMOVE,
                        ..
                    }
                )
            })
            .count()
    }

    fn open_registry(&mut self) {
        self.client.send(1, GET_REGISTRY, &[REGISTRY]);
        self.client.messages();
    }
}

#[test]
fn a_new_default_feedback_is_sent_to_the_known_feedbacks() {
    let mut setup = Setup::new();
    let _resource = setup.known_default_feedback();

    setup
        .state
        .set_default_feedback(&setup.global, &feedback_of([argb(), xrgb()]));

    assert!(opcodes(&mut setup.client).contains(&FEEDBACK_DONE));
}

#[test]
fn a_default_feedback_equal_to_the_current_one_is_not_sent_again() {
    let mut setup = Setup::new();
    let _resource = setup.known_default_feedback();

    setup
        .state
        .set_default_feedback(&setup.global, &feedback_of([argb()]));

    assert!(opcodes(&mut setup.client).is_empty());
}

#[test]
fn a_default_feedback_for_a_global_that_is_gone_is_ignored() {
    let mut setup = Setup::new();
    let _resource = setup.known_default_feedback();
    let display = setup.client.handle();
    let global = setup.global;
    setup.state.destroy_global::<RawState>(&display, global);

    setup
        .state
        .set_default_feedback(&global, &feedback_of([argb(), xrgb()]));

    assert!(opcodes(&mut setup.client).is_empty());
}

#[test]
fn a_disabled_global_is_removed_from_the_registry() {
    let mut setup = Setup::new();
    setup.open_registry();
    let display = setup.client.handle();

    setup.state.disable_global::<RawState>(&display, &setup.global);

    assert_eq!(setup.registry_removals(), 1);
}

#[test]
fn a_destroyed_global_is_removed_from_the_registry_and_forgotten() {
    let mut setup = Setup::new();
    setup.open_registry();
    let display = setup.client.handle();
    let id = setup.global.id;

    setup.state.destroy_global::<RawState>(&display, setup.global);

    assert_eq!(setup.registry_removals(), 1);
    assert!(!setup.state.globals.contains_key(&id));
}

fn surface_state(surface: &WlSurface, feedback: &DmabufFeedback) -> SurfaceDmabufFeedbackState {
    compositor::with_states(surface, |states| {
        states
            .data_map
            .insert_if_missing_threadsafe(|| SurfaceDmabufFeedbackState {
                inner: Arc::new(Mutex::new(SurfaceDmabufFeedbackStateInner {
                    feedback: feedback.clone(),
                    known_instances: Vec::new(),
                })),
            });
        SurfaceDmabufFeedbackState::from_states(states).unwrap().clone()
    })
}

#[test]
fn a_surface_without_feedback_has_no_feedback_state() {
    let client = RawClient::new();
    let surface = client.surface();

    let found = compositor::with_states(&surface, |states| {
        SurfaceDmabufFeedbackState::from_states(states).is_some()
    });

    assert!(!found);
}

#[test]
fn the_feedback_state_of_a_surface_is_found_in_its_states() {
    let client = RawClient::new();
    let surface = client.surface();
    surface_state(&surface, &feedback_of([argb()]));

    let found = compositor::with_states(&surface, |states| {
        SurfaceDmabufFeedbackState::from_states(states).is_some()
    });

    assert!(found);
}

#[test]
fn a_new_surface_feedback_is_sent_to_the_instances_and_kept() {
    let mut client = RawClient::new();
    let surface = client.surface();
    let state = surface_state(&surface, &feedback_of([argb()]));
    let resource = new_feedback_resource(&client, 6, Some(&surface));
    state.add_instance(&resource);
    let new = feedback_of([argb(), xrgb()]);

    state.set_feedback(&new);

    assert!(opcodes(&mut client).contains(&FEEDBACK_DONE));
    assert_eq!(state.inner.lock().unwrap().feedback, new);
}

#[test]
fn the_same_surface_feedback_again_is_not_sent() {
    let mut client = RawClient::new();
    let surface = client.surface();
    let state = surface_state(&surface, &feedback_of([argb()]));
    let resource = new_feedback_resource(&client, 6, Some(&surface));
    state.add_instance(&resource);

    state.set_feedback(&feedback_of([argb()]));

    assert!(opcodes(&mut client).is_empty());
}

#[test]
fn an_instance_that_was_removed_gets_no_more_feedback() {
    let mut client = RawClient::new();
    let surface = client.surface();
    let state = surface_state(&surface, &feedback_of([argb()]));
    let removed = new_feedback_resource(&client, 6, Some(&surface));
    let kept = new_feedback_resource(&client, 6, Some(&surface));
    state.add_instance(&removed);
    state.add_instance(&kept);

    state.remove_instance(&removed);
    state.set_feedback(&feedback_of([argb(), xrgb()]));

    let sent_to: Vec<u32> = client
        .messages()
        .into_iter()
        .filter_map(|message| match message {
            Message::Event {
                object,
                opcode: FEEDBACK_DONE,
                ..
            } => Some(object),
            _ => None,
        })
        .collect();
    assert_eq!(sent_to, vec![RawClient::id_of(&kept)]);
}
