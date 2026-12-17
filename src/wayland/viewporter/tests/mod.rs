// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the requests of `wp_viewporter` and `wp_viewport`, written on the wire by a fake client

use proptest::prelude::*;
use wayland_server::{Display, protocol::wl_surface::WlSurface};

use super::*;
use crate::wayland::buffer::raw_client::{RawClient, RawState, fixed};

const GET_VIEWPORT: u16 = 1;
const SET_SOURCE: u16 = 1;
const SET_DESTINATION: u16 = 2;
const SURFACE_DESTROY: u16 = 0;
const SURFACE_COMMIT: u16 = 6;
const VIEWPORT_DESTROY: u16 = 0;

const VIEWPORT_EXISTS: u32 = 0;
const BAD_VALUE: u32 = 0;
const BAD_SIZE: u32 = 1;
const OUT_OF_BUFFER: u32 = 2;
const NO_SURFACE: u32 = 3;

/// The ids the client picked for its objects
const VIEWPORT: u32 = 2;
const SECOND_VIEWPORT: u32 = 3;
const THIRD_VIEWPORT: u32 = 4;

struct Fixture {
    client: RawClient,
    surface: WlSurface,
    manager: u32,
}

impl Fixture {
    fn without_viewport() -> Self {
        let client = RawClient::new();
        let surface = client.surface();
        let manager = client
            .client
            .create_resource::<wp_viewporter::WpViewporter, GlobalData, RawState>(
                &client.handle(),
                1,
                GlobalData,
            )
            .unwrap();
        Self {
            manager: RawClient::id_of(&manager),
            client,
            surface,
        }
    }

    /// A client with a surface and the viewport it asked for
    fn new() -> Self {
        let mut fixture = Self::without_viewport();
        fixture.get_viewport(VIEWPORT);
        assert_eq!(fixture.error(), None);
        fixture
    }

    fn get_viewport(&mut self, id: u32) {
        let surface = RawClient::id_of(&self.surface);
        self.client.send(self.manager, GET_VIEWPORT, &[id, surface]);
    }

    fn pending(&self) -> ViewportCachedState {
        with_states(&self.surface, |states| {
            *states.cached_state.get::<ViewportCachedState>().pending()
        })
    }

    fn current(&self) -> ViewportCachedState {
        with_states(&self.surface, |states| {
            *states.cached_state.get::<ViewportCachedState>().current()
        })
    }

    fn set_source(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let words = [fixed(x), fixed(y), fixed(w), fixed(h)];
        self.client.send(VIEWPORT, SET_SOURCE, &words);
    }

    fn set_destination(&mut self, w: i32, h: i32) {
        self.client.send(VIEWPORT, SET_DESTINATION, &[w as u32, h as u32]);
    }

    fn commit(&mut self) {
        let surface = RawClient::id_of(&self.surface);
        self.client.send(surface, SURFACE_COMMIT, &[]);
    }

    fn error(&mut self) -> Option<(u32, u32)> {
        self.client.protocol_error()
    }
}

mod bind;
mod requests;
mod validity;
