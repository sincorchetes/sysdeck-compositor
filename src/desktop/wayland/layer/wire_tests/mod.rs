// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The layer map of an output, with the layer surfaces of a client the compositor maps on it

use super::*;
use crate::{
    desktop::LayerMap,
    output::Mode,
    wayland::{
        fuzz::client::FuzzClient,
        wire::{events_in, string_words},
    },
};

mod arrange;
mod map;
mod render;
mod surface;

// the opcodes of the requests of a layer surface
const SET_SIZE: u16 = 0;
const SET_ANCHOR: u16 = 1;
const SET_EXCLUSIVE_ZONE: u16 = 2;
const SET_MARGIN: u16 = 3;
const SET_KEYBOARD_INTERACTIVITY: u16 = 4;
const ACK_CONFIGURE: u16 = 6;
const LAYER_SURFACE_DESTROY: u16 = 7;
const SET_EXCLUSIVE_EDGE: u16 = 9;
const SURFACE_COMMIT: u16 = 6;
const SURFACE_ATTACH: u16 = 1;
const CONFIGURE: u16 = 0;

// the edges of an anchor on the wire
pub(super) const TOP: u32 = 1;
pub(super) const BOTTOM: u32 = 2;
pub(super) const LEFT: u32 = 4;
pub(super) const RIGHT: u32 = 8;

// the layers on the wire
pub(super) const BOTTOM_LAYER: u32 = 1;
pub(super) const TOP_LAYER: u32 = 2;
pub(super) const OVERLAY_LAYER: u32 = 3;

/// What a client asks of a layer surface
#[derive(Clone, Copy)]
pub(super) struct Ask {
    pub(super) layer: u32,
    pub(super) anchor: u32,
    pub(super) size: (u32, u32),
    pub(super) zone: i32,
    /// top, right, bottom, left
    pub(super) margin: (i32, i32, i32, i32),
}

impl Ask {
    pub(super) fn new(anchor: u32, size: (u32, u32), zone: i32) -> Self {
        Self {
            layer: TOP_LAYER,
            anchor,
            size,
            zone,
            margin: (0, 0, 0, 0),
        }
    }

    pub(super) fn margin(self, top: i32, right: i32, bottom: i32, left: i32) -> Self {
        Self {
            margin: (top, right, bottom, left),
            ..self
        }
    }

    pub(super) fn on(self, layer: u32) -> Self {
        Self { layer, ..self }
    }
}

/// A client whose layer surfaces the compositor maps on the output, which is 1920 by 1080
pub(super) struct Shelf {
    pub(super) client: FuzzClient,
    shell: u32,
    output: u32,
}

/// A layer surface of the client: its `wl_surface` and its `zwlr_layer_surface_v1`
#[derive(Clone, Copy)]
pub(super) struct Panel {
    pub(super) surface: u32,
    pub(super) layer_surface: u32,
}

impl Shelf {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        client.map_layers();
        let shell = client.objects_of("zwlr_layer_shell_v1")[0];
        let output = client.objects_of("wl_output")[0];
        client.messages();
        Self {
            client,
            shell,
            output,
        }
    }

    /// A layer surface that asks for what `ask` says and is committed once, so that it is configured
    pub(super) fn panel(&mut self, ask: Ask) -> Panel {
        let panel = self.unconfigured(ask);
        self.client.send(panel.surface, SURFACE_COMMIT, &[]);
        self.client.messages();
        panel
    }

    /// A layer surface that asked for what `ask` says and has not committed
    pub(super) fn unconfigured(&mut self, ask: Ask) -> Panel {
        let surface = self.client.new_surface();
        let mut after = vec![surface, self.output, ask.layer];
        after.extend(string_words("panel"));
        let layer_surface = self.client.make(self.shell, 0, &[], &after);
        let (top, right, bottom, left) = ask.margin;
        self.client
            .send(layer_surface, SET_SIZE, &[ask.size.0, ask.size.1]);
        self.client.send(layer_surface, SET_ANCHOR, &[ask.anchor]);
        self.client
            .send(layer_surface, SET_EXCLUSIVE_ZONE, &[ask.zone as u32]);
        self.client.send(
            layer_surface,
            SET_MARGIN,
            &[top as u32, right as u32, bottom as u32, left as u32],
        );
        Panel {
            surface,
            layer_surface,
        }
    }

    pub(super) fn commit(&mut self, panel: Panel) {
        self.client.send(panel.surface, SURFACE_COMMIT, &[]);
    }

    /// A layer of 16 by 16 pixels in the bottom right corner that acked its configure and has a buffer, so
    /// that it has a geometry
    pub(super) fn corner(&mut self) -> Panel {
        let panel = self.unconfigured(Ask::new(BOTTOM | RIGHT, (16, 16), 0));
        self.commit(panel);
        let configures = events_in(&self.client.messages(), panel.layer_surface);
        let serial = configures.last().expect("a configure").1[0];
        self.client.send(panel.layer_surface, ACK_CONFIGURE, &[serial]);
        let buffer = self.client.objects_of("wl_buffer")[0];
        self.client.send(panel.surface, SURFACE_ATTACH, &[buffer, 0, 0]);
        self.commit(panel);
        assert_eq!(self.client.protocol_error(), None);
        panel
    }

    /// Where the map put the layer the client made `index`th, and the size it was given
    pub(super) fn arranged(&mut self, index: usize) -> Rectangle<i32, Logical> {
        self.client.with_layer_map(|_, layers| {
            let layer = &layers[index];
            let location = layer_state(layer).location.expect("the layer is mapped");
            let size = layer
                .layer_surface()
                .with_pending_state(|state| state.size)
                .expect("the layer was given a size");
            Rectangle::new(location, size)
        })
    }

    /// The part of the output that no layer claims
    pub(super) fn zone(&mut self) -> Rectangle<i32, Logical> {
        self.client.with_layer_map(|map, _| map.non_exclusive_zone())
    }

    pub(super) fn with_map<T>(&mut self, f: impl FnOnce(&mut LayerMap, &[LayerSurface]) -> T) -> T {
        self.client.with_layer_map(f)
    }
}

pub(super) fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (w, h).into())
}
