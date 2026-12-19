// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The presentation feedback of a surface tree: taken for an output, shown, discarded or lost

use std::collections::HashMap;

use wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind;

use super::*;
use crate::{
    backend::renderer::element::RenderElementPresentationState,
    output::{Output, PhysicalProperties, Subpixel},
    utils::Monotonic,
    wayland::wire::events_in,
};

const FEEDBACK: u16 = 1;
const SURFACE_COMMIT: u16 = 6;
const SYNC_OUTPUT: u16 = 0;
const PRESENTED: u16 = 1;
const DISCARDED: u16 = 2;
const ZERO_COPY: u32 = 8;
const VSYNC: u32 = 1;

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

/// A shown window with a feedback the client asked for and committed
fn asked() -> (Windowed, WlSurface, u32) {
    let (mut windowed, surface) = shown();
    let id = windowed.menus.window.surface;
    let client = &mut windowed.menus.shell.client;
    let presentation = client.objects_of("wp_presentation")[0];
    let callback = client.make(presentation, FEEDBACK, &[id], &[]);
    client.send(id, SURFACE_COMMIT, &[]);
    client.messages();
    (windowed, surface, callback)
}

fn waiting(windowed: &Windowed) -> usize {
    windowed
        .menus
        .shell
        .client
        .feedback_counts(windowed.menus.window.surface)
        .1
}

#[test]
fn the_feedback_of_a_surface_on_the_output_goes_to_the_output_with_the_flags_asked() {
    let (windowed, surface, _callback) = asked();
    let output = windowed.menus.shell.client.layer_output();
    let mut feedback = OutputPresentationFeedback::new(&output);
    assert_eq!(waiting(&windowed), 1);

    take_presentation_feedback_surface_tree(
        &surface,
        &mut feedback,
        |_, _| Some(output.clone()),
        |_, _| Kind::ZeroCopy,
    );

    assert_eq!(waiting(&windowed), 0);
    assert_eq!(feedback.callbacks.len(), 1);
    assert_eq!(feedback.callbacks[0].flags, Kind::ZeroCopy);
    assert_eq!(feedback.output(), Some(output));
}

#[test]
fn the_feedback_of_a_surface_that_is_not_on_the_output_stays_where_it_is() {
    let (windowed, surface, _callback) = asked();
    let output = windowed.menus.shell.client.layer_output();
    let mut feedback = OutputPresentationFeedback::new(&output);

    take_presentation_feedback_surface_tree(
        &surface,
        &mut feedback,
        |_, _| Some(another_output()),
        |_, _| Kind::empty(),
    );
    take_presentation_feedback_surface_tree(&surface, &mut feedback, |_, _| None, |_, _| Kind::empty());

    assert_eq!(waiting(&windowed), 1);
    assert!(feedback.callbacks.is_empty());
}

#[test]
fn a_surface_without_feedback_adds_nothing() {
    let (windowed, surface) = shown();
    let output = windowed.menus.shell.client.layer_output();
    let mut feedback = OutputPresentationFeedback::new(&output);

    take_presentation_feedback_surface_tree(
        &surface,
        &mut feedback,
        |_, _| Some(output.clone()),
        |_, _| Kind::empty(),
    );

    assert!(feedback.callbacks.is_empty());
}

#[test]
fn a_frame_that_was_shown_tells_the_client_with_the_flags_of_the_surface_and_of_the_frame() {
    let (mut windowed, _, callback) = asked();
    let output = windowed.menus.shell.client.layer_output();
    let mut feedback = OutputPresentationFeedback::new(&output);
    windowed.window.take_presentation_feedback(
        &mut feedback,
        |_, _| Some(output.clone()),
        |_, _| Kind::ZeroCopy,
    );
    assert_eq!(feedback.callbacks.len(), 1);

    feedback.presented::<Duration, Monotonic>(
        Duration::new((7 << 32) + 5, 250),
        Refresh::fixed(Duration::from_nanos(16_666_666)),
        (3 << 32) + 9,
        Kind::Vsync,
    );

    let events = events_in(&windowed.menus.shell.client.messages(), callback);
    assert_eq!(
        events.last().unwrap(),
        &(PRESENTED, vec![7, 5, 250, 16_666_666, 3, 9, VSYNC | ZERO_COPY])
    );
    assert!(events.iter().any(|(opcode, _)| *opcode == SYNC_OUTPUT));
    assert!(feedback.callbacks.is_empty());
}

#[test]
fn a_frame_for_an_output_that_is_gone_is_discarded_and_has_no_output() {
    let (mut windowed, surface, callback) = asked();
    let gone = another_output();
    let mut feedback = OutputPresentationFeedback::new(&gone);
    take_presentation_feedback_surface_tree(
        &surface,
        &mut feedback,
        |_, _| Some(gone.clone()),
        |_, _| Kind::empty(),
    );
    drop(gone);
    assert_eq!(feedback.output(), None);

    feedback.presented::<Duration, Monotonic>(Duration::from_secs(1), Refresh::Unknown, 1, Kind::Vsync);

    assert_eq!(
        events_in(&windowed.menus.shell.client.messages(), callback),
        vec![(DISCARDED, vec![])]
    );
}

#[test]
fn a_frame_that_was_not_shown_is_discarded_by_saying_so_and_by_being_dropped() {
    let (mut windowed, surface, callback) = asked();
    let output = windowed.menus.shell.client.layer_output();
    let mut feedback = OutputPresentationFeedback::new(&output);
    take_presentation_feedback_surface_tree(
        &surface,
        &mut feedback,
        |_, _| Some(output.clone()),
        |_, _| Kind::empty(),
    );

    feedback.discarded();
    assert_eq!(
        events_in(&windowed.menus.shell.client.messages(), callback),
        vec![(DISCARDED, vec![])]
    );

    let client = &mut windowed.menus.shell.client;
    let id = windowed.menus.window.surface;
    let presentation = client.objects_of("wp_presentation")[0];
    let second = client.make(presentation, FEEDBACK, &[id], &[]);
    client.send(id, SURFACE_COMMIT, &[]);
    client.messages();
    let mut dropped = OutputPresentationFeedback::new(&output);
    take_presentation_feedback_surface_tree(
        &surface,
        &mut dropped,
        |_, _| Some(output.clone()),
        |_, _| Kind::empty(),
    );

    drop(dropped);

    assert_eq!(
        events_in(&windowed.menus.shell.client.messages(), second),
        vec![(DISCARDED, vec![])]
    );
}

fn states_with(id: Id, state: RenderElementPresentationState) -> RenderElementStates {
    RenderElementStates {
        states: HashMap::from([(
            id,
            RenderElementState {
                visible_area: 10,
                presentation_state: state,
                needs_capture: false,
            },
        )]),
    }
}

#[test]
fn a_surface_that_is_scanned_out_without_a_copy_says_so() {
    let (_windowed, surface) = shown();
    let zero_copy = states_with(Id::from(&surface), RenderElementPresentationState::ZeroCopy);
    let rendered = states_with(
        Id::from(&surface),
        RenderElementPresentationState::Rendering { reason: None },
    );

    assert_eq!(
        surface_presentation_feedback_flags_from_states(&surface, None, &zero_copy),
        Kind::ZeroCopy
    );
    assert_eq!(
        surface_presentation_feedback_flags_from_states(&surface, None, &rendered),
        Kind::empty()
    );
    assert_eq!(
        surface_presentation_feedback_flags_from_states(&surface, None, &RenderElementStates::default()),
        Kind::empty()
    );
}

#[test]
fn the_namespace_of_a_surface_is_the_one_its_state_is_found_by() {
    let (_windowed, surface) = shown();
    let namespaced = states_with(
        Id::from(&surface).namespaced(7),
        RenderElementPresentationState::ZeroCopy,
    );

    assert_eq!(
        surface_presentation_feedback_flags_from_states(&surface, Some(7), &namespaced),
        Kind::ZeroCopy
    );
    assert_eq!(
        surface_presentation_feedback_flags_from_states(&surface, None, &namespaced),
        Kind::empty()
    );
}
