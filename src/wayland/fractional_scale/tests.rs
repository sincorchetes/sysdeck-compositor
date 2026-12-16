// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the fractional scale a client asks for and the scale the compositor tells it

use proptest::prelude::*;

use super::*;
use crate::wayland::buffer::raw_client::{Message, RawClient, RawState};

const GET_FRACTIONAL_SCALE: u16 = 1;
const OBJECT_DESTROY: u16 = 0;
const PREFERRED_SCALE: u16 = 0;
const FRACTIONAL_SCALE_EXISTS: u32 = 0;

const SCALE_OBJECT: u32 = 2;
const SECOND_SCALE_OBJECT: u32 = 3;

struct Fixture {
    client: RawClient,
    surface: wl_surface::WlSurface,
    manager: u32,
}

impl Fixture {
    fn new() -> Self {
        let client = RawClient::new();
        let surface = client.surface();
        let manager = client
            .client
            .create_resource::<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, GlobalData, RawState>(
                &client.handle(),
                1,
                GlobalData,
            )
            .unwrap();
        Self {
            manager: RawClient::id_of(&manager),
            client,
            surface,
        }
    }

    fn get_fractional_scale(&mut self, id: u32) {
        let surface = RawClient::id_of(&self.surface);
        self.client
            .send(self.manager, GET_FRACTIONAL_SCALE, &[id, surface]);
    }

    fn tell_scale(&self, scale: f64) {
        with_states(&self.surface, |states| {
            with_fractional_scale(states, |state| state.set_preferred_scale(scale));
        });
    }

    /// The scales the client was told, in 120ths, for the object `id`
    fn scales_told(&mut self, id: u32) -> Vec<u32> {
        self.client
            .messages()
            .into_iter()
            .filter_map(|message| match message {
                Message::Event { object, opcode, args } if object == id && opcode == PREFERRED_SCALE => {
                    Some(u32::from_ne_bytes(args[0..4].try_into().unwrap()))
                }
                _ => None,
            })
            .collect()
    }
}

#[test]
fn asking_for_a_fractional_scale_tells_the_compositor() {
    let mut fixture = Fixture::new();

    fixture.get_fractional_scale(SCALE_OBJECT);

    assert_eq!(fixture.client.state().fractional_scales, 1);
    assert_eq!(fixture.client.protocol_error(), None);
}

#[test]
fn a_client_that_binds_the_manager_through_the_registry_can_ask_for_a_scale_and_destroy_the_manager() {
    // a client takes its ids one after the other: the registry is 2, so the manager is 3
    const MANAGER: u32 = 3;
    const MANAGER_DESTROY: u16 = 0;
    let mut client = RawClient::new();
    client.bind_interface("wp_fractional_scale_manager_v1", 1, MANAGER);
    let surface = client.surface();

    client.send(MANAGER, GET_FRACTIONAL_SCALE, &[4, RawClient::id_of(&surface)]);
    client.send(MANAGER, MANAGER_DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(client.state().fractional_scales, 1);
}

#[test]
fn a_second_fractional_scale_for_the_same_surface_is_a_protocol_error() {
    let mut fixture = Fixture::new();
    fixture.get_fractional_scale(SCALE_OBJECT);

    fixture.get_fractional_scale(SECOND_SCALE_OBJECT);

    let code = fixture.client.protocol_error().map(|(_, code)| code);
    assert_eq!(code, Some(FRACTIONAL_SCALE_EXISTS));
    assert_eq!(fixture.client.state().fractional_scales, 1);
}

#[test]
#[ignore = "bug: fractional_scale_exists is an error of the manager but is posted on the wl_surface"]
fn the_error_of_a_second_fractional_scale_is_posted_on_the_manager() {
    let mut fixture = Fixture::new();
    fixture.get_fractional_scale(SCALE_OBJECT);

    fixture.get_fractional_scale(SECOND_SCALE_OBJECT);

    assert_eq!(
        fixture.client.protocol_error(),
        Some((fixture.manager, FRACTIONAL_SCALE_EXISTS))
    );
}

#[test]
fn a_fractional_scale_can_be_asked_again_after_the_first_is_destroyed() {
    let mut fixture = Fixture::new();
    fixture.get_fractional_scale(SCALE_OBJECT);
    fixture.client.send(SCALE_OBJECT, OBJECT_DESTROY, &[]);

    fixture.get_fractional_scale(SECOND_SCALE_OBJECT);

    assert_eq!(fixture.client.protocol_error(), None);
    assert_eq!(fixture.client.state().fractional_scales, 2);
}

#[test]
fn the_scale_set_before_the_client_asks_is_sent_at_once() {
    let mut fixture = Fixture::new();
    fixture.tell_scale(1.5);

    fixture.get_fractional_scale(SCALE_OBJECT);

    assert_eq!(fixture.scales_told(SCALE_OBJECT), [180]);
}

#[test]
fn nothing_is_sent_before_a_scale_is_set() {
    let mut fixture = Fixture::new();

    fixture.get_fractional_scale(SCALE_OBJECT);

    assert_eq!(fixture.scales_told(SCALE_OBJECT), Vec::<u32>::new());
}

#[test]
fn a_new_scale_is_sent_and_the_same_scale_is_not_sent_twice() {
    let mut fixture = Fixture::new();
    fixture.get_fractional_scale(SCALE_OBJECT);

    fixture.tell_scale(1.25);
    fixture.tell_scale(1.25);
    fixture.tell_scale(2.0);

    assert_eq!(fixture.scales_told(SCALE_OBJECT), [150, 240]);
}

#[test]
fn a_destroyed_fractional_scale_is_told_nothing() {
    let mut fixture = Fixture::new();
    fixture.get_fractional_scale(SCALE_OBJECT);
    fixture.client.send(SCALE_OBJECT, OBJECT_DESTROY, &[]);

    fixture.tell_scale(2.0);

    assert_eq!(fixture.scales_told(SCALE_OBJECT), Vec::<u32>::new());
    assert_eq!(fixture.client.protocol_error(), None);
}

#[test]
fn the_state_remembers_the_preferred_scale() {
    let mut state = FractionalScaleState::default();
    assert_eq!(state.preferred_scale(), None);

    state.set_preferred_scale(1.75);

    assert_eq!(state.preferred_scale(), Some(1.75));
}

proptest! {
    #[test]
    fn the_scale_on_the_wire_is_the_scale_in_120ths_rounded(scale in 0.01f64..1000.0) {
        let mut fixture = Fixture::new();
        fixture.get_fractional_scale(SCALE_OBJECT);

        fixture.tell_scale(scale);

        prop_assert_eq!(fixture.scales_told(SCALE_OBJECT), [(scale * 120.0).round() as u32]);
    }
}
