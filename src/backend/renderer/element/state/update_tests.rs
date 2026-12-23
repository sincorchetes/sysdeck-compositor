// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Which output the element is shown on first, as the frames come: the cases of `update_from_render_element_states`

use super::tests::{bigger_area, never_asked, output, states, stored_area};
use super::*;

#[test]
fn an_element_that_is_not_shown_and_has_no_output_gives_nothing() {
    let id = Id::new();
    let screen = output("a", 60_000);
    let mut primary = PrimaryScanoutOutput::default();

    let updated = primary.update_from_render_element_states(id, &screen, None, &states(&[]), never_asked);

    assert!(updated.is_none());
    assert!(primary.current_output().is_none());
}

#[test]
fn an_element_shown_with_no_output_takes_the_output_it_is_shown_on() {
    let id = Id::new();
    let screen = output("a", 60_000);
    let mut primary = PrimaryScanoutOutput::default();
    let frame = states(&[(&id, RenderElementState::rendered(10))]);

    let updated = primary.update_from_render_element_states(id, &screen, None, &frame, never_asked);

    assert_eq!(updated, Some(screen.clone()));
    assert_eq!(primary.current_output(), Some(screen));
    assert_eq!(stored_area(&primary), 10);
}

#[test]
fn an_element_shown_again_on_its_output_keeps_it_and_takes_the_new_state() {
    let id = Id::new();
    let screen = output("a", 60_000);
    let mut primary = PrimaryScanoutOutput::default();
    primary.update_from_render_element_states(
        id.clone(),
        &screen,
        None,
        &states(&[(&id, RenderElementState::rendered(10))]),
        never_asked,
    );

    let updated = primary.update_from_render_element_states(
        id.clone(),
        &screen,
        None,
        &states(&[(&id, RenderElementState::rendered(50))]),
        never_asked,
    );

    assert_eq!(updated, Some(screen));
    assert_eq!(stored_area(&primary), 50);
}

#[test]
fn an_element_on_another_output_is_given_to_the_one_the_compare_function_chooses() {
    let id = Id::new();
    let (first, second) = (output("a", 60_000), output("b", 60_000));
    let mut primary = PrimaryScanoutOutput::default();
    primary.update_from_render_element_states(
        id.clone(),
        &first,
        None,
        &states(&[(&id, RenderElementState::rendered(10))]),
        never_asked,
    );

    let bigger = primary.update_from_render_element_states(
        id.clone(),
        &second,
        None,
        &states(&[(&id, RenderElementState::rendered(30))]),
        bigger_area,
    );
    assert_eq!(bigger, Some(second.clone()), "it shows more on the second");
    assert_eq!(primary.current_output(), Some(second.clone()));
    assert_eq!(stored_area(&primary), 30);

    let smaller = primary.update_from_render_element_states(
        id.clone(),
        &first,
        None,
        &states(&[(&id, RenderElementState::rendered(5))]),
        bigger_area,
    );
    assert_eq!(
        smaller,
        Some(second.clone()),
        "it shows less on the first, so the second stays"
    );
    assert_eq!(primary.current_output(), Some(second));
}

#[test]
fn the_compare_function_is_given_the_current_state_and_then_the_new_one() {
    let id = Id::new();
    let (first, second) = (output("a", 60_000), output("b", 60_000));
    let mut primary = PrimaryScanoutOutput::default();
    primary.update_from_render_element_states(
        id.clone(),
        &first,
        None,
        &states(&[(&id, RenderElementState::rendered(100))]),
        never_asked,
    );

    // `bigger_area` takes the second only if its area is greater than the one it holds for the first, which is 100
    let kept = primary.update_from_render_element_states(
        id.clone(),
        &second,
        None,
        &states(&[(&id, RenderElementState::rendered(99))]),
        bigger_area,
    );

    assert_eq!(kept, Some(first));
}

#[test]
fn an_element_that_is_no_longer_shown_leaves_its_output_and_one_that_is_shown_elsewhere_does_not() {
    let id = Id::new();
    let (first, second) = (output("a", 60_000), output("b", 60_000));
    let mut primary = PrimaryScanoutOutput::default();
    primary.update_from_render_element_states(
        id.clone(),
        &first,
        None,
        &states(&[(&id, RenderElementState::rendered(10))]),
        never_asked,
    );

    let elsewhere = primary.update_from_render_element_states(
        id.clone(),
        &second,
        None,
        &states(&[(&id, RenderElementState::skipped())]),
        never_asked,
    );
    assert_eq!(
        elsewhere,
        Some(first.clone()),
        "it was not shown on the second, so the first stays"
    );
    assert_eq!(primary.current_output(), Some(first.clone()));

    let gone = primary.update_from_render_element_states(
        id.clone(),
        &first,
        None,
        &states(&[(&id, RenderElementState::skipped())]),
        never_asked,
    );
    assert!(gone.is_none());
    assert!(primary.current_output().is_none());
}

#[test]
fn an_output_that_was_dropped_is_replaced_without_asking_the_compare_function() {
    let id = Id::new();
    let (first, second) = (output("a", 60_000), output("b", 60_000));
    let mut primary = PrimaryScanoutOutput::default();
    primary.update_from_render_element_states(
        id.clone(),
        &first,
        None,
        &states(&[(&id, RenderElementState::rendered(10))]),
        never_asked,
    );
    drop(first);
    assert!(primary.current_output().is_none());

    let updated = primary.update_from_render_element_states(
        id.clone(),
        &second,
        None,
        &states(&[(&id, RenderElementState::rendered(1))]),
        never_asked,
    );

    assert_eq!(updated, Some(second.clone()));
    assert_eq!(primary.current_output(), Some(second));
}

#[test]
fn an_element_that_is_not_shown_and_whose_output_was_dropped_gives_nothing() {
    let id = Id::new();
    let (first, second) = (output("a", 60_000), output("b", 60_000));
    let mut primary = PrimaryScanoutOutput::default();
    primary.update_from_render_element_states(
        id.clone(),
        &first,
        None,
        &states(&[(&id, RenderElementState::rendered(10))]),
        never_asked,
    );
    drop(first);

    let updated = primary.update_from_render_element_states(id, &second, None, &states(&[]), never_asked);

    assert!(updated.is_none());
}

#[test]
fn the_namespace_is_part_of_the_id_the_states_are_looked_up_by() {
    let id = Id::new();
    let screen = output("a", 60_000);
    let frame = states(&[(&id.namespaced(7), RenderElementState::rendered(10))]);
    let mut primary = PrimaryScanoutOutput::default();

    let without = primary.update_from_render_element_states(id.clone(), &screen, None, &frame, never_asked);
    assert!(
        without.is_none(),
        "the frame has the element under the namespace 7"
    );

    let with = primary.update_from_render_element_states(id, &screen, Some(7), &frame, never_asked);
    assert_eq!(with, Some(screen));
}

#[test]
fn a_primary_scanout_output_with_nothing_stored_has_no_current_output() {
    assert!(PrimaryScanoutOutput::default().current_output().is_none());
}
