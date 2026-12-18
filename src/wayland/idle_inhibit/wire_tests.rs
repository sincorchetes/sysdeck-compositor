// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_idle_inhibit_manager_v1` through a fake client

use crate::wayland::fuzz::{IdleCall, client::FuzzClient};

const MANAGER_DESTROY: u16 = 0;
const CREATE_INHIBITOR: u16 = 1;
const INHIBITOR_DESTROY: u16 = 0;

struct Idle {
    client: FuzzClient,
    manager: u32,
    surface: u32,
}

impl Idle {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("zwp_idle_inhibit_manager_v1")[0];
        let surface = client.new_surface();
        client.messages();
        Self {
            client,
            manager,
            surface,
        }
    }

    fn inhibitor(&mut self, surface: u32) -> u32 {
        let inhibitor = self.client.make(self.manager, CREATE_INHIBITOR, &[], &[surface]);
        self.client.messages();
        inhibitor
    }
}

#[test]
fn an_inhibitor_tells_the_compositor_which_surface_keeps_the_screen_awake() {
    let mut idle = Idle::new();
    assert!(idle.client.idle_calls().is_empty());
    idle.inhibitor(idle.surface);
    assert_eq!(idle.client.idle_calls(), vec![IdleCall::Inhibit(idle.surface)]);
    assert!(idle.client.protocol_error().is_none());
}

#[test]
fn destroying_the_inhibitor_tells_the_compositor_to_let_the_screen_sleep() {
    let mut idle = Idle::new();
    let inhibitor = idle.inhibitor(idle.surface);
    idle.client.send(inhibitor, INHIBITOR_DESTROY, &[]);
    idle.client.messages();
    assert_eq!(
        idle.client.idle_calls(),
        vec![IdleCall::Inhibit(idle.surface), IdleCall::Uninhibit(idle.surface)]
    );
}

#[test]
fn every_inhibitor_of_a_surface_counts_on_its_own() {
    let mut idle = Idle::new();
    let first = idle.inhibitor(idle.surface);
    let second = idle.inhibitor(idle.surface);
    idle.client.send(first, INHIBITOR_DESTROY, &[]);
    idle.client.messages();
    assert_eq!(
        idle.client.idle_calls(),
        vec![
            IdleCall::Inhibit(idle.surface),
            IdleCall::Inhibit(idle.surface),
            IdleCall::Uninhibit(idle.surface)
        ]
    );
    idle.client.send(second, INHIBITOR_DESTROY, &[]);
    idle.client.messages();
    assert_eq!(idle.client.idle_calls().len(), 4);
}

#[test]
fn the_inhibitors_of_two_surfaces_are_told_apart() {
    let mut idle = Idle::new();
    let other = idle.client.new_surface();
    idle.inhibitor(idle.surface);
    let inhibitor = idle.inhibitor(other);
    idle.client.send(inhibitor, INHIBITOR_DESTROY, &[]);
    idle.client.messages();
    assert_eq!(
        idle.client.idle_calls(),
        vec![
            IdleCall::Inhibit(idle.surface),
            IdleCall::Inhibit(other),
            IdleCall::Uninhibit(other)
        ]
    );
}

#[test]
fn an_inhibitor_outlives_its_manager() {
    let mut idle = Idle::new();
    let inhibitor = idle.inhibitor(idle.surface);
    idle.client.send(idle.manager, MANAGER_DESTROY, &[]);
    idle.client.send(inhibitor, INHIBITOR_DESTROY, &[]);
    idle.client.messages();
    assert!(idle.client.protocol_error().is_none());
    assert_eq!(idle.client.idle_calls().len(), 2);
}

#[test]
fn destroying_the_manager_alone_changes_nothing() {
    let mut idle = Idle::new();
    idle.client.send(idle.manager, MANAGER_DESTROY, &[]);
    idle.client.messages();
    assert!(idle.client.idle_calls().is_empty());
}
