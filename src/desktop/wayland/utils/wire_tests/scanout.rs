// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The primary scanout output of a surface and the frame callbacks that go with it

use std::collections::HashMap;

use super::*;
use crate::{
    backend::renderer::element::{RenderElementPresentationState, default_primary_scanout_output_compare},
    output::{Output, PhysicalProperties, Subpixel},
    wayland::{compositor::with_states, wire::events_in},
};

const SURFACE_COMMIT: u16 = 6;
const SURFACE_FRAME: u16 = 3;
const CALLBACK_DONE: u16 = 0;

fn another_output() -> Output {
    Output::new(
        "another".into(),
        PhysicalProperties {
            size: (200, 150).into(),
            subpixel: Subpixel::Unknown,
            make: "fuzz".into(),
            model: "fuzz".into(),
            serial_number: "1".into(),
        },
    )
}

fn presented(surface: &WlSurface, visible_area: usize) -> RenderElementStates {
    RenderElementStates {
        states: HashMap::from([(
            Id::from(surface),
            RenderElementState {
                visible_area,
                presentation_state: RenderElementPresentationState::Rendering { reason: None },
                needs_capture: false,
            },
        )]),
    }
}

#[test]
fn a_surface_has_no_primary_scanout_output_until_one_is_given_and_keeps_it() {
    let (windowed, surface) = shown();
    let output = windowed.menus.shell.client.layer_output();
    assert!(
        with_states(&surface, |states| surface_primary_scanout_output(
            &surface, states
        ))
        .is_none()
    );

    let updated = with_states(&surface, |states| {
        update_surface_primary_scanout_output(
            &surface,
            &output,
            states,
            None,
            &presented(&surface, 100),
            default_primary_scanout_output_compare,
        )
    });

    assert_eq!(updated, Some(output.clone()));
    assert_eq!(
        with_states(&surface, |states| surface_primary_scanout_output(
            &surface, states
        )),
        Some(output)
    );
}

#[test]
fn a_surface_that_was_not_presented_gets_no_primary_scanout_output() {
    let (windowed, surface) = shown();
    let output = windowed.menus.shell.client.layer_output();

    let updated = with_states(&surface, |states| {
        update_surface_primary_scanout_output(
            &surface,
            &output,
            states,
            None,
            &RenderElementStates::default(),
            default_primary_scanout_output_compare,
        )
    });

    assert_eq!(updated, None);
}

#[test]
fn a_namespace_makes_the_surface_another_element() {
    let (windowed, surface) = shown();
    let output = windowed.menus.shell.client.layer_output();
    let namespaced = RenderElementStates {
        states: HashMap::from([(
            Id::from(&surface).namespaced(7),
            presented(&surface, 100).states.into_values().next().unwrap(),
        )]),
    };

    let (plain, with_namespace) = with_states(&surface, |states| {
        (
            update_surface_primary_scanout_output(
                &surface,
                &output,
                states,
                None,
                &namespaced,
                default_primary_scanout_output_compare,
            ),
            update_surface_primary_scanout_output(
                &surface,
                &output,
                states,
                Some(7),
                &namespaced,
                default_primary_scanout_output_compare,
            ),
        )
    });

    assert_eq!(plain, None);
    assert_eq!(with_namespace, Some(output));
}

/// The client asks for a frame; gives what it was sent when the surface is on `primary` and `output` is shown
fn frame_asked(windowed: &mut Windowed, output: &Output, primary: Option<Output>) -> Vec<(u16, Vec<u32>)> {
    let id = windowed.menus.window.surface;
    let surface = windowed.surface();
    let callback = windowed.menus.shell.client.make(id, SURFACE_FRAME, &[], &[]);
    windowed.menus.shell.client.send(id, SURFACE_COMMIT, &[]);
    windowed.menus.shell.client.messages();
    send_frames_surface_tree(&surface, output, ms(100), None, move |_, _| primary.clone());
    events_in(&windowed.menus.shell.client.messages(), callback)
}

#[test]
fn a_frame_goes_only_to_the_surface_that_is_on_the_output_asked() {
    let (mut windowed, _) = shown();
    let output = windowed.menus.shell.client.layer_output();

    assert_eq!(
        frame_asked(&mut windowed, &output, Some(another_output())),
        vec![],
        "it is on another output"
    );
    assert_eq!(
        frame_asked(&mut windowed, &output, None),
        vec![],
        "it is on none, and without a throttle nothing is overdue"
    );
    assert_eq!(
        frame_asked(&mut windowed, &output, Some(output.clone())),
        vec![(CALLBACK_DONE, vec![100])]
    );
}

#[test]
fn a_surface_tree_is_given_to_a_function_surface_by_surface() {
    let (_windowed, surface) = shown();
    let mut seen = Vec::new();

    with_surfaces_surface_tree(&surface, |surface, _| seen.push(surface.clone()));

    assert_eq!(seen, vec![surface]);
}
