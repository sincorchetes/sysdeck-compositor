// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `xdg_system_bell_v1` through a fake client

use crate::wayland::fuzz::client::FuzzClient;

const DESTROY: u16 = 0;
const RING: u16 = 1;

fn bell() -> (FuzzClient, u32) {
    let mut client = FuzzClient::new();
    let bell = client.objects_of("xdg_system_bell_v1")[0];
    client.messages();
    (client, bell)
}

#[test]
fn a_ring_without_a_surface_reaches_the_compositor() {
    let (mut client, bell) = bell();
    client.send(bell, RING, &[0]);
    client.messages();
    assert_eq!(client.bell_calls(), vec![None]);
    assert!(client.protocol_error().is_none());
}

#[test]
fn a_ring_for_a_surface_names_the_surface() {
    let (mut client, bell) = bell();
    let surface = client.new_surface();
    client.send(bell, RING, &[surface]);
    client.messages();
    client.send(bell, RING, &[0]);
    client.messages();
    assert_eq!(client.bell_calls(), vec![Some(surface), None]);
}

#[test]
fn destroying_the_bell_rings_nothing() {
    let (mut client, bell) = bell();
    client.send(bell, DESTROY, &[]);
    client.messages();
    assert!(client.bell_calls().is_empty());
    assert!(client.protocol_error().is_none());
}
