// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The layers of the output of the fuzzer, mapped as a window manager does, for the tests of the layer map

use super::client::FuzzClient;
use crate::{
    desktop::{LayerMap, LayerSurface, layer_map_for_output},
    output::Output,
};

impl FuzzClient {
    /// From now on the buffers the client commits are kept for the renderer, so that the surfaces have boxes
    #[cfg(test)]
    pub(crate) fn keep_buffers(&mut self) {
        self.state.shells.keeps_buffers = true;
    }

    /// From now on the layer surfaces of the client are mapped on the output, which arranges them
    #[cfg(test)]
    pub(crate) fn map_layers(&mut self) {
        self.state.shells.map_layers = true;
    }

    /// The output the layers are mapped on
    #[cfg(test)]
    pub(crate) fn layer_output(&self) -> Output {
        self.state.input.output.clone()
    }

    /// Runs `f` with the layer map of the output and the layers that were mapped on it, oldest first
    #[cfg(test)]
    pub(crate) fn with_layer_map<T>(&mut self, f: impl FnOnce(&mut LayerMap, &[LayerSurface]) -> T) -> T {
        let output = self.state.input.output.clone();
        let mut map = layer_map_for_output(&output);
        f(&mut map, &self.state.shells.layers)
    }
}
