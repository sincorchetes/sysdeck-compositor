// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zwp_keyboard_shortcuts_inhibit_manager_v1` through a fake client

use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::server::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;

use super::KeyboardShortcutsInhibitor;
use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

const MANAGER_DESTROY: u16 = 0;
const INHIBIT_SHORTCUTS: u16 = 1;
const INHIBITOR_DESTROY: u16 = 0;
const ACTIVE: u16 = 0;
const INACTIVE: u16 = 1;
const ALREADY_INHIBITED: u32 = 0;

struct Inhibiting {
    client: FuzzClient,
    manager: u32,
    seat: u32,
    surface: u32,
}

impl Inhibiting {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("zwp_keyboard_shortcuts_inhibit_manager_v1")[0];
        let seat = client.objects_of("wl_seat")[0];
        let surface = client.new_surface();
        client.messages();
        Self {
            client,
            manager,
            seat,
            surface,
        }
    }

    fn inhibit(&mut self, surface: u32) -> u32 {
        let inhibitor = self
            .client
            .make(self.manager, INHIBIT_SHORTCUTS, &[], &[surface, self.seat]);
        self.client.messages();
        inhibitor
    }

    /// The inhibitor the compositor holds for a surface of the client
    fn found(&mut self, surface: u32) -> Option<KeyboardShortcutsInhibitor> {
        let surface = self.client.server_surface(surface);
        self.client.shortcuts_inhibitor_of(&surface)
    }
}

#[test]
fn a_new_inhibitor_waits_for_the_compositor_to_activate_it() {
    let mut inhibiting = Inhibiting::new();
    let inhibitor = inhibiting.inhibit(inhibiting.surface);
    let found = inhibiting.found(inhibiting.surface).expect("the inhibitor");
    assert!(!found.is_active());
    assert!(!inhibiting.client.shortcuts_inhibited());
    assert!(inhibiting.client.protocol_error().is_none());
    assert!(
        inhibiting
            .client
            .has_object::<ZwpKeyboardShortcutsInhibitorV1>(inhibitor)
    );
}

#[test]
fn activating_and_inactivating_tell_the_client() {
    let mut inhibiting = Inhibiting::new();
    let inhibitor = inhibiting.inhibit(inhibiting.surface);
    let found = inhibiting.found(inhibiting.surface).unwrap();

    found.activate();
    assert!(found.is_active());
    assert!(inhibiting.client.shortcuts_inhibited());
    assert_eq!(
        events_in(&inhibiting.client.messages(), inhibitor),
        vec![(ACTIVE, vec![])]
    );

    found.inactivate();
    assert!(!found.is_active());
    assert!(!inhibiting.client.shortcuts_inhibited());
    assert_eq!(
        events_in(&inhibiting.client.messages(), inhibitor),
        vec![(INACTIVE, vec![])]
    );
}

#[test]
fn the_seat_is_inhibited_while_any_inhibitor_is_active() {
    let mut inhibiting = Inhibiting::new();
    let other = inhibiting.client.new_surface();
    inhibiting.inhibit(inhibiting.surface);
    inhibiting.inhibit(other);
    let first = inhibiting.found(inhibiting.surface).unwrap();
    let second = inhibiting.found(other).unwrap();

    second.activate();
    assert!(inhibiting.client.shortcuts_inhibited());
    first.activate();
    second.inactivate();
    assert!(inhibiting.client.shortcuts_inhibited());
    first.inactivate();
    assert!(!inhibiting.client.shortcuts_inhibited());
}

#[test]
fn a_second_inhibitor_for_the_same_surface_is_an_error_of_the_manager() {
    let mut inhibiting = Inhibiting::new();
    inhibiting.inhibit(inhibiting.surface);
    inhibiting.client.make(
        inhibiting.manager,
        INHIBIT_SHORTCUTS,
        &[],
        &[inhibiting.surface, inhibiting.seat],
    );
    assert_eq!(
        inhibiting.client.protocol_error(),
        Some((inhibiting.manager, ALREADY_INHIBITED))
    );
}

#[test]
fn the_same_seat_bound_twice_is_still_one_seat() {
    let mut inhibiting = Inhibiting::new();
    inhibiting.inhibit(inhibiting.surface);
    let second_seat = inhibiting.client.bind_global_at("wl_seat", 1);
    inhibiting.client.messages();
    inhibiting.client.make(
        inhibiting.manager,
        INHIBIT_SHORTCUTS,
        &[],
        &[inhibiting.surface, second_seat],
    );
    assert_eq!(
        inhibiting.client.protocol_error(),
        Some((inhibiting.manager, ALREADY_INHIBITED))
    );
}

#[test]
fn two_surfaces_can_each_have_an_inhibitor() {
    let mut inhibiting = Inhibiting::new();
    let other = inhibiting.client.new_surface();
    inhibiting.inhibit(inhibiting.surface);
    inhibiting.inhibit(other);
    assert!(inhibiting.client.protocol_error().is_none());
    assert!(inhibiting.found(other).is_some());
}

#[test]
fn destroying_the_inhibitor_takes_it_from_the_seat_and_allows_a_new_one() {
    let mut inhibiting = Inhibiting::new();
    let inhibitor = inhibiting.inhibit(inhibiting.surface);
    inhibiting.found(inhibiting.surface).unwrap().activate();
    assert!(inhibiting.client.shortcuts_inhibited());

    inhibiting.client.send(inhibitor, INHIBITOR_DESTROY, &[]);
    inhibiting.client.messages();
    assert!(!inhibiting.client.shortcuts_inhibited());
    assert!(inhibiting.found(inhibiting.surface).is_none());

    inhibiting.inhibit(inhibiting.surface);
    assert!(inhibiting.client.protocol_error().is_none());
}

#[test]
fn an_inhibitor_outlives_its_manager() {
    let mut inhibiting = Inhibiting::new();
    let inhibitor = inhibiting.inhibit(inhibiting.surface);
    inhibiting.client.send(inhibiting.manager, MANAGER_DESTROY, &[]);
    inhibiting.client.send(inhibitor, INHIBITOR_DESTROY, &[]);
    assert!(inhibiting.client.protocol_error().is_none());
}

#[test]
fn the_inhibitor_knows_its_seat_and_its_surface() {
    let mut inhibiting = Inhibiting::new();
    inhibiting.inhibit(inhibiting.surface);
    let surface = inhibiting.client.server_surface(inhibiting.surface);
    let found = inhibiting.found(inhibiting.surface).unwrap();
    assert_eq!(found.wl_surface(), &surface);
    assert!(found.seat(&inhibiting.client.display_handle()).is_some());
}
