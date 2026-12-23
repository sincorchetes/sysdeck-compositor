// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The output that the default function prefers: the one that refreshes faster, or that shows twice as much

use super::tests::{bare_output, output};
use super::*;

fn compared(current: (&Output, usize), next: (&Output, usize)) -> bool {
    let chosen = default_primary_scanout_output_compare(
        current.0,
        &RenderElementState::rendered(current.1),
        next.0,
        &RenderElementState::rendered(next.1),
    );
    chosen == next.0
}

#[test]
fn the_default_compare_takes_the_next_output_when_it_refreshes_faster() {
    let (current, faster, same, slower) = (
        output("current", 60_000),
        output("faster", 144_000),
        output("same", 60_000),
        output("slower", 30_000),
    );

    assert!(compared((&current, 10), (&faster, 10)));
    assert!(
        !compared((&current, 10), (&same, 10)),
        "the same refresh is not faster"
    );
    assert!(!compared((&current, 10), (&slower, 10)));
}

#[test]
fn the_default_compare_takes_the_next_output_when_it_shows_at_least_twice_as_much() {
    let (current, next) = (output("current", 60_000), output("next", 60_000));

    assert!(compared((&current, 10), (&next, 20)), "twice as much");
    assert!(compared((&current, 10), (&next, 21)));
    assert!(!compared((&current, 10), (&next, 19)), "a little less than twice");
    assert!(
        !compared((&current, 10), (&next, 15)),
        "one and a half is not twice"
    );
    assert!(!compared((&current, 10), (&next, 10)));
}

#[test]
fn the_default_compare_takes_the_next_output_for_either_reason_alone() {
    let (current, faster, slower) = (
        output("current", 60_000),
        output("faster", 144_000),
        output("slower", 30_000),
    );

    assert!(
        compared((&current, 10), (&faster, 1)),
        "it refreshes faster and shows little"
    );
    assert!(
        compared((&current, 10), (&slower, 100)),
        "it shows far more and refreshes slower"
    );
    assert!(!compared((&current, 10), (&slower, 1)), "neither reason");
}

#[test]
fn the_default_compare_does_not_take_an_output_with_no_mode_for_its_refresh() {
    let current = output("current", 60_000);
    let no_mode = bare_output("none");

    assert!(!compared((&current, 10), (&no_mode, 10)), "the next has no mode");
    assert!(
        !compared((&no_mode, 10), (&current, 10)),
        "the current has no mode"
    );
    assert!(
        compared((&no_mode, 10), (&current, 20)),
        "but the area still counts"
    );
}
