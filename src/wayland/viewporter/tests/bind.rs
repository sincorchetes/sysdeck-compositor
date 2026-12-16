// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of a client that binds `wp_viewporter` through the registry, the way a real one does

use super::*;

// a client takes its ids one after the other: the registry is 2, so the manager is 3
const MANAGER: u32 = 3;
const BOUND_VIEWPORT: u32 = 4;
const MANAGER_DESTROY: u16 = 0;

#[test]
fn a_client_that_binds_the_viewporter_gets_a_manager_that_makes_viewports() {
    let mut client = RawClient::new();
    client.bind_interface("wp_viewporter", 1, MANAGER);
    let surface = client.surface();

    client.send(
        MANAGER,
        GET_VIEWPORT,
        &[BOUND_VIEWPORT, RawClient::id_of(&surface)],
    );
    client.send(BOUND_VIEWPORT, SET_DESTINATION, &[10, 20]);

    assert_eq!(client.protocol_error(), None);
    let pending = with_states(&surface, |states| {
        *states.cached_state.get::<ViewportCachedState>().pending()
    });
    assert_eq!(pending.dst, Some((10, 20).into()));
}

#[test]
fn a_client_can_destroy_the_manager_and_keep_the_viewport_it_made() {
    let mut client = RawClient::new();
    client.bind_interface("wp_viewporter", 1, MANAGER);
    let surface = client.surface();
    client.send(
        MANAGER,
        GET_VIEWPORT,
        &[BOUND_VIEWPORT, RawClient::id_of(&surface)],
    );

    client.send(MANAGER, MANAGER_DESTROY, &[]);
    client.send(BOUND_VIEWPORT, SET_DESTINATION, &[30, 40]);

    assert_eq!(client.protocol_error(), None);
    let pending = with_states(&surface, |states| {
        *states.cached_state.get::<ViewportCachedState>().pending()
    });
    assert_eq!(pending.dst, Some((30, 40).into()));
}
