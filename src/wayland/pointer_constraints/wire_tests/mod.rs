// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_pointer_constraints_v1` through a fake client: locking and confining the pointer

mod lifecycle;

use crate::wayland::{
    fuzz::{
        client::FuzzClient,
        constraints::{ConstraintCall, ConstraintView},
    },
    wire::events_in,
};

pub(super) const MANAGER_DESTROY: u16 = 0;
pub(super) const LOCK_POINTER: u16 = 1;
pub(super) const CONFINE_POINTER: u16 = 2;
pub(super) const OBJECT_DESTROY: u16 = 0;
pub(super) const SET_CURSOR_POSITION_HINT: u16 = 1;
pub(super) const LOCKED_SET_REGION: u16 = 2;
pub(super) const CONFINED_SET_REGION: u16 = 1;
pub(super) const LOCKED: u16 = 0;
pub(super) const UNLOCKED: u16 = 1;
pub(super) const CONFINED: u16 = 0;
pub(super) const UNCONFINED: u16 = 1;
pub(super) const ONESHOT: u32 = 1;
pub(super) const PERSISTENT: u32 = 2;
pub(super) const ALREADY_CONSTRAINED: u32 = 1;
pub(super) const COMMIT: u16 = 6;
pub(super) const ADD: u16 = 1;

/// A client with a pointer and a surface
pub(super) struct Grip {
    pub(super) client: FuzzClient,
    pub(super) manager: u32,
    pub(super) pointer: u32,
    pub(super) surface: u32,
}

impl Grip {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let seat = client.objects_of("wl_seat")[0];
        let manager = client.objects_of("zwp_pointer_constraints_v1")[0];
        let pointer = client.make(seat, 0, &[], &[]);
        let surface = client.new_surface();
        client.messages();
        Self {
            client,
            manager,
            pointer,
            surface,
        }
    }

    pub(super) fn lock(&mut self, region: u32, lifetime: u32) -> u32 {
        self.client.make(
            self.manager,
            LOCK_POINTER,
            &[],
            &[self.surface, self.pointer, region, lifetime],
        )
    }

    pub(super) fn confine(&mut self, region: u32, lifetime: u32) -> u32 {
        self.client.make(
            self.manager,
            CONFINE_POINTER,
            &[],
            &[self.surface, self.pointer, region, lifetime],
        )
    }

    /// A region with this many rectangles
    pub(super) fn region(&mut self, rectangles: usize) -> u32 {
        let compositor = self.client.objects_of("wl_compositor")[0];
        let region = self.client.make(compositor, 1, &[], &[]);
        for n in 0..rectangles as u32 {
            self.client.send(region, ADD, &[n * 10, 0, 5, 5]);
        }
        region
    }

    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    pub(super) fn constraint(&mut self) -> Option<ConstraintView> {
        self.client.messages();
        self.client.constraint_of(self.surface)
    }
}

#[test]
fn locking_the_pointer_makes_a_constraint_that_is_not_active_yet() {
    let mut grip = Grip::new();

    grip.lock(0, PERSISTENT);

    assert_eq!(grip.client.constraint_calls(), vec![ConstraintCall::New]);
    assert_eq!(
        grip.constraint(),
        Some(ConstraintView {
            locked: true,
            active: false,
            region: None,
            hint: None
        })
    );
}

#[test]
fn confining_the_pointer_makes_a_constraint_of_the_other_kind() {
    let mut grip = Grip::new();

    grip.confine(0, PERSISTENT);

    assert_eq!(
        grip.constraint().map(|c| (c.locked, c.active)),
        Some((false, false))
    );
}

#[test]
fn a_surface_with_a_constraint_cannot_have_another_for_the_same_pointer() {
    for second_is_confine in [false, true] {
        let mut grip = Grip::new();
        grip.lock(0, PERSISTENT);
        grip.client.messages();

        if second_is_confine {
            grip.confine(0, PERSISTENT);
        } else {
            grip.lock(0, PERSISTENT);
        }

        assert_eq!(
            grip.client.protocol_error(),
            Some((grip.manager, ALREADY_CONSTRAINED)),
            "{second_is_confine}"
        );
    }
}

#[test]
fn the_compositor_activates_a_lock_and_the_client_is_told_once() {
    let mut grip = Grip::new();
    let lock = grip.lock(0, PERSISTENT);
    grip.client.messages();

    grip.client.activate_constraint(grip.surface);
    grip.client.activate_constraint(grip.surface);

    assert_eq!(grip.events(lock), vec![(LOCKED, vec![])]);
    assert_eq!(grip.constraint().map(|c| c.active), Some(true));
}

#[test]
fn the_compositor_activates_a_confinement_and_the_client_is_told_once() {
    let mut grip = Grip::new();
    let confinement = grip.confine(0, PERSISTENT);
    grip.client.messages();

    grip.client.activate_constraint(grip.surface);
    grip.client.activate_constraint(grip.surface);

    assert_eq!(grip.events(confinement), vec![(CONFINED, vec![])]);
}

#[test]
fn a_persistent_constraint_stays_after_it_is_deactivated_and_can_work_again() {
    let mut grip = Grip::new();
    let lock = grip.lock(0, PERSISTENT);
    grip.client.activate_constraint(grip.surface);
    grip.client.messages();

    grip.client.deactivate_constraint(grip.surface);
    assert_eq!(grip.events(lock), vec![(UNLOCKED, vec![])]);
    assert_eq!(grip.constraint().map(|c| c.active), Some(false));

    grip.client.activate_constraint(grip.surface);
    assert_eq!(grip.events(lock), vec![(LOCKED, vec![])]);
}

#[test]
fn a_oneshot_constraint_is_gone_once_it_is_deactivated() {
    for confine in [false, true] {
        let mut grip = Grip::new();
        let object = if confine {
            grip.confine(0, ONESHOT)
        } else {
            grip.lock(0, ONESHOT)
        };
        grip.client.activate_constraint(grip.surface);
        grip.client.messages();

        grip.client.deactivate_constraint(grip.surface);

        let expected = if confine { UNCONFINED } else { UNLOCKED };
        assert_eq!(grip.events(object), vec![(expected, vec![])], "{confine}");
        assert_eq!(grip.constraint(), None, "{confine}");
    }
}

#[test]
fn a_constraint_that_was_not_active_is_not_deactivated() {
    let mut grip = Grip::new();
    let lock = grip.lock(0, ONESHOT);
    grip.client.messages();

    grip.client.deactivate_constraint(grip.surface);

    assert_eq!(grip.events(lock), vec![]);
    assert!(grip.constraint().is_some());
}
