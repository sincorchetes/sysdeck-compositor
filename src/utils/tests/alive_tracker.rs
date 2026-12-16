// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use crate::utils::{DeadResource, IsAlive, UnmanagedResource, alive_tracker::AliveTracker};

struct Fake(bool);

impl IsAlive for Fake {
    fn alive(&self) -> bool {
        self.0
    }
}

#[test]
fn a_new_tracker_is_alive_until_it_is_told_otherwise() {
    let tracker = AliveTracker::default();
    assert!(tracker.alive());
    tracker.destroy_notify();
    assert!(!tracker.alive());
    // being told twice changes nothing
    tracker.destroy_notify();
    assert!(!tracker.alive());
}

#[test]
fn a_reference_is_alive_as_the_thing_it_points_to() {
    assert!(IsAlive::alive(&&Fake(true)));
    assert!(!IsAlive::alive(&&Fake(false)));
    assert!(IsAlive::alive(&&&Fake(true)));
}

#[test]
fn the_errors_about_resources_say_what_happened() {
    assert_eq!(
        UnmanagedResource.to_string(),
        "This resource is not managed by Smithay."
    );
    assert_eq!(
        DeadResource.to_string(),
        "This resource has been destroyed and can no longer be used."
    );
    let _: &dyn std::error::Error = &UnmanagedResource;
    let _: &dyn std::error::Error = &DeadResource;
}
