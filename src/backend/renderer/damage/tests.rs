// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::time::Instant;

use super::*;
use crate::backend::renderer::element::{
    Kind,
    solid::{SolidColorBuffer, SolidColorRenderElement},
};

const SIZE: (i32, i32) = (800, 600);
const COLOR: Color32F = Color32F::new(0.1, 0.2, 0.3, 1.0);
const OTHER: Color32F = Color32F::new(0.4, 0.5, 0.6, 1.0);

fn tracker() -> OutputDamageTracker {
    OutputDamageTracker::new(SIZE, 1.0, Transform::Normal)
}

fn at(buffer: &SolidColorBuffer, x: i32, y: i32, alpha: f32) -> SolidColorRenderElement {
    SolidColorRenderElement::from_buffer(buffer, (x, y), 1.0, alpha, Kind::Unspecified)
}

/// The damage of one pass, or `None` when nothing has to be drawn.
fn damage(
    tracker: &mut OutputDamageTracker,
    elements: &[SolidColorRenderElement],
) -> Option<Vec<Rectangle<i32, Physical>>> {
    let (damage, _) = tracker.damage_output(0, elements).unwrap();
    damage.cloned()
}

#[test]
fn the_first_pass_damages_the_whole_output() {
    let buffer = SolidColorBuffer::new((100, 100), COLOR);
    let mut tracker = tracker();

    let first = damage(&mut tracker, &[at(&buffer, 10, 10, 1.0)]);

    assert_eq!(first, Some(vec![Rectangle::from_size(SIZE.into())]));
}

#[test]
fn a_pass_with_nothing_changed_has_no_damage() {
    let buffer = SolidColorBuffer::new((100, 100), COLOR);
    let mut tracker = tracker();
    let elements = [at(&buffer, 10, 10, 1.0)];

    damage(&mut tracker, &elements);
    // an age of 1 is the buffer of the pass before: only the changes are drawn
    let (second, _) = tracker.damage_output(1, &elements).unwrap();

    assert_eq!(second, None);
}

#[test]
fn a_moved_element_damages_where_it_was_and_where_it_is() {
    let buffer = SolidColorBuffer::new((100, 100), COLOR);
    let mut tracker = tracker();
    damage(&mut tracker, &[at(&buffer, 0, 0, 1.0)]);

    let (moved, _) = tracker.damage_output(1, &[at(&buffer, 300, 0, 1.0)]).unwrap();
    let moved = moved.cloned().unwrap_or_default();

    let old = Rectangle::new((0, 0).into(), (100, 100).into());
    let new = Rectangle::new((300, 0).into(), (100, 100).into());
    assert!(moved.contains(&old), "the old place: {moved:?}");
    assert!(moved.contains(&new), "the new place: {moved:?}");
}

#[test]
fn a_new_color_damages_only_the_element_that_changed() {
    let mut still = SolidColorBuffer::new((100, 100), COLOR);
    let mut changed = SolidColorBuffer::new((100, 100), COLOR);
    let mut tracker = tracker();
    let both = |a: &SolidColorBuffer, b: &SolidColorBuffer| [at(a, 0, 0, 1.0), at(b, 200, 0, 1.0)];
    damage(&mut tracker, &both(&still, &changed));

    changed.set_color(OTHER);
    still.set_color(COLOR);
    let (next, _) = tracker.damage_output(1, &both(&still, &changed)).unwrap();

    assert_eq!(
        next.cloned(),
        Some(vec![Rectangle::new((200, 0).into(), (100, 100).into())])
    );
}

#[test]
fn an_element_behind_an_opaque_one_is_not_drawn_and_has_no_damage() {
    let wall = SolidColorBuffer::new(SIZE, COLOR);
    let hidden = SolidColorBuffer::new((100, 100), COLOR);
    let mut tracker = tracker();
    // front to back: the opaque wall first
    let elements = [at(&wall, 0, 0, 1.0), at(&hidden, 10, 10, 1.0)];
    damage(&mut tracker, &elements);

    let mut recolored = hidden.clone();
    recolored.set_color(OTHER);
    let (next, states) = tracker
        .damage_output(1, &[at(&wall, 0, 0, 1.0), at(&recolored, 10, 10, 1.0)])
        .unwrap();

    assert_eq!(next, None, "what nobody sees is not damage");
    assert!(
        states.states.values().any(|state| state.visible_area == 0),
        "the element behind the wall has no visible area"
    );
}

/// How long the damage of one pass takes with many elements, printed and never asserted: a time
/// depends on the load of the machine, so this is for a person to read.
/// `cargo test --release ... damage_cost -- --ignored --nocapture`
#[test]
#[ignore = "a measure to read, not a check"]
#[allow(clippy::disallowed_macros)] // the numbers are for a person to read on the terminal
fn damage_cost_by_number_of_elements() {
    for count in [50_i32, 100, 200] {
        let columns = 20;
        let buffers: Vec<SolidColorBuffer> = (0..count)
            .map(|_| SolidColorBuffer::new((30, 20), COLOR))
            .collect();
        let mut tracker = tracker();
        let place = |buffers: &[SolidColorBuffer], alpha: f32| -> Vec<SolidColorRenderElement> {
            buffers
                .iter()
                .enumerate()
                .map(|(index, buffer)| {
                    let index = index as i32;
                    at(buffer, (index % columns) * 38, (index / columns) * 28, alpha)
                })
                .collect()
        };

        let still = place(&buffers, 1.0);
        damage(&mut tracker, &still);

        let passes = 2_000;
        let start = Instant::now();
        for _ in 0..passes {
            let _ = tracker.damage_output(1, &still).unwrap();
        }
        let per_pass = start.elapsed() / passes;
        eprintln!("{count} elements, nothing changed: {per_pass:?} per pass");

        // every element translucent: none hides another, the worst for the opaque regions
        let glass = place(&buffers, 0.5);
        damage(&mut tracker, &glass);
        let start = Instant::now();
        for _ in 0..passes {
            let _ = tracker.damage_output(1, &glass).unwrap();
        }
        let per_pass = start.elapsed() / passes;
        eprintln!("{count} elements, all translucent: {per_pass:?} per pass");
    }
}
