// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Which output an element is shown on first, and what a frame says of each element
//!
//! The outputs are real `Output`s with a mode, and the states are the ones a frame would give.

use super::*;
use crate::output::{Mode, PhysicalProperties, Subpixel};

pub(super) fn output(name: &str, refresh: i32) -> Output {
    let output = bare_output(name);
    output.change_current_state(
        Some(Mode {
            size: (1920, 1080).into(),
            refresh,
        }),
        None,
        None,
        None,
    );
    output
}

/// An output that has no mode
pub(super) fn bare_output(name: &str) -> Output {
    Output::new(
        name.into(),
        PhysicalProperties {
            size: (300, 200).into(),
            subpixel: Subpixel::Unknown,
            make: "test".into(),
            model: "test".into(),
            serial_number: "1".into(),
        },
    )
}

pub(super) fn states(entries: &[(&Id, RenderElementState)]) -> RenderElementStates {
    RenderElementStates {
        states: entries
            .iter()
            .map(|(id, state)| ((*id).clone(), *state))
            .collect(),
    }
}

/// The preferred output is the one whose element shows more
pub(super) fn bigger_area<'a>(
    current: &'a Output,
    current_state: &'a RenderElementState,
    next: &'a Output,
    next_state: &'a RenderElementState,
) -> &'a Output {
    if next_state.visible_area > current_state.visible_area {
        next
    } else {
        current
    }
}

pub(super) fn never_asked<'a>(
    _: &'a Output,
    _: &'a RenderElementState,
    _: &'a Output,
    _: &'a RenderElementState,
) -> &'a Output {
    panic!("the compare function was not to be asked");
}

pub(super) fn stored_area(primary: &PrimaryScanoutOutput) -> usize {
    primary.0.as_ref().expect("an output is stored").1.visible_area
}

#[test]
fn a_skipped_element_has_no_area_and_a_rendered_one_keeps_its_area() {
    let skipped = RenderElementState::skipped();
    let rendered = RenderElementState::rendered(42);

    assert_eq!(skipped.visible_area, 0);
    assert_eq!(
        skipped.presentation_state,
        RenderElementPresentationState::Skipped
    );
    assert!(!skipped.needs_capture);
    assert_eq!(rendered.visible_area, 42);
    assert_eq!(
        rendered.presentation_state,
        RenderElementPresentationState::Rendering { reason: None }
    );
    assert!(!rendered.needs_capture);
}

#[test]
fn an_element_is_presented_when_the_frame_has_it_and_did_not_skip_it() {
    let (shown, hidden, zero_copy, unknown) = (Id::new(), Id::new(), Id::new(), Id::new());
    let mut scanned_out = RenderElementState::rendered(5);
    scanned_out.presentation_state = RenderElementPresentationState::ZeroCopy;
    let frame = states(&[
        (&shown, RenderElementState::rendered(5)),
        (&hidden, RenderElementState::skipped()),
        (&zero_copy, scanned_out),
    ]);

    assert!(frame.element_was_presented(shown.clone()));
    assert!(!frame.element_was_presented(hidden.clone()));
    assert!(frame.element_was_presented(zero_copy));
    assert!(
        !frame.element_was_presented(unknown.clone()),
        "an element that is not in the frame"
    );
    assert_eq!(
        frame.element_render_state(shown).map(|state| state.visible_area),
        Some(5)
    );
    assert!(frame.element_render_state(hidden).is_some());
    assert!(frame.element_render_state(unknown).is_none());
}
