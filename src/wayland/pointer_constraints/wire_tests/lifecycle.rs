// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The region and the cursor position hint of a constraint, and the end of it

use super::*;

#[test]
fn the_region_of_a_constraint_is_the_one_it_was_made_with() {
    let mut grip = Grip::new();
    let region = grip.region(2);

    grip.lock(region, PERSISTENT);

    assert_eq!(grip.constraint().and_then(|c| c.region), Some(2));
}

#[test]
fn a_new_region_takes_effect_at_the_next_commit_for_a_lock_and_for_a_confinement() {
    for confine in [false, true] {
        let mut grip = Grip::new();
        let object = if confine {
            grip.confine(0, PERSISTENT)
        } else {
            grip.lock(0, PERSISTENT)
        };
        let region = grip.region(3);
        let opcode = if confine {
            CONFINED_SET_REGION
        } else {
            LOCKED_SET_REGION
        };

        grip.client.send(object, opcode, &[region]);
        assert_eq!(grip.constraint().and_then(|c| c.region), None, "{confine}");
        grip.client.send(grip.surface, COMMIT, &[]);

        assert_eq!(grip.constraint().and_then(|c| c.region), Some(3), "{confine}");
        grip.client.send(object, opcode, &[0]);
        grip.client.send(grip.surface, COMMIT, &[]);
        assert_eq!(grip.constraint().and_then(|c| c.region), None, "{confine}");
    }
}

#[test]
fn a_cursor_position_hint_is_told_to_the_compositor_at_the_next_commit_once() {
    let mut grip = Grip::new();
    let lock = grip.lock(0, PERSISTENT);
    grip.client
        .send(lock, SET_CURSOR_POSITION_HINT, &[5 * 256, 6 * 256]);
    grip.client.messages();
    assert!(
        !grip
            .client
            .constraint_calls()
            .iter()
            .any(|c| matches!(c, ConstraintCall::Hint(..)))
    );

    grip.client.send(grip.surface, COMMIT, &[]);
    grip.client.send(grip.surface, COMMIT, &[]);
    grip.client.messages();

    let hints: Vec<_> = grip
        .client
        .constraint_calls()
        .into_iter()
        .filter(|c| matches!(c, ConstraintCall::Hint(..)))
        .collect();
    assert_eq!(hints, vec![ConstraintCall::Hint(5.0, 6.0)]);
    assert_eq!(grip.constraint().and_then(|c| c.hint), Some((5.0, 6.0)));
}

#[test]
fn a_cursor_position_hint_means_nothing_for_a_confinement_and_a_commit_changes_nothing() {
    let mut grip = Grip::new();
    grip.confine(0, PERSISTENT);

    grip.client.send(grip.surface, COMMIT, &[]);
    grip.client.messages();

    assert!(
        !grip
            .client
            .constraint_calls()
            .iter()
            .any(|c| matches!(c, ConstraintCall::Hint(..)))
    );
}

#[test]
fn destroying_a_constraint_tells_the_compositor_and_forgets_it() {
    let mut grip = Grip::new();
    let lock = grip.lock(0, PERSISTENT);
    grip.client.messages();

    grip.client.send(lock, OBJECT_DESTROY, &[]);
    grip.client.messages();

    assert_eq!(
        grip.client.constraint_calls(),
        vec![ConstraintCall::New, ConstraintCall::Destroyed]
    );
    assert_eq!(grip.constraint(), None);
    grip.lock(0, PERSISTENT);
    grip.client.messages();
    assert_eq!(grip.client.protocol_error(), None);
}

#[test]
fn a_pointer_that_leaves_the_surface_stops_the_constraint_and_the_compositor_is_told() {
    let mut grip = Grip::new();
    let lock = grip.lock(0, PERSISTENT);
    grip.client.pointer_moves(grip.surface, 1.0, 1.0);
    grip.client.activate_constraint(grip.surface);
    grip.client.messages();

    grip.client.pointer_leaves();

    assert!(grip.events(lock).contains(&(UNLOCKED, vec![])));
    assert!(
        grip.client
            .constraint_calls()
            .contains(&ConstraintCall::PointerLeft)
    );
}

#[test]
fn a_pointer_that_leaves_a_surface_with_a_constraint_that_is_not_active_tells_nothing() {
    let mut grip = Grip::new();
    grip.lock(0, PERSISTENT);
    grip.client.pointer_moves(grip.surface, 1.0, 1.0);
    grip.client.messages();

    grip.client.pointer_leaves();

    assert!(
        !grip
            .client
            .constraint_calls()
            .contains(&ConstraintCall::PointerLeft)
    );
}

#[test]
fn the_manager_can_be_destroyed() {
    let mut grip = Grip::new();

    grip.client.send(grip.manager, MANAGER_DESTROY, &[]);
    grip.client.messages();

    assert_eq!(grip.client.protocol_error(), None);
}
