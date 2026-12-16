// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::Mutex;

use wayland_protocols_wlr::layer_shell::v1::server::zwlr_layer_shell_v1::{self, ZwlrLayerShellV1};
use wayland_protocols_wlr::layer_shell::v1::server::zwlr_layer_surface_v1;
use wayland_protocols_wlr::layer_shell::v1::server::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;
use wayland_server::protocol::wl_surface;
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, Resource, Weak};

use crate::utils::{
    Serial,
    alive_tracker::{AliveTracker, IsAlive},
};
use crate::wayland::shell::xdg::XdgPopupSurfaceData;
use crate::wayland::{Dispatch2, GlobalData, GlobalDispatch2, compositor, shell::wlr_layer::Layer};

use crate::wayland::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, LAYER_SURFACE_ROLE, LayerSurfaceAttributes, LayerSurfaceCachedState,
    LayerSurfaceData, Margins, WlrLayerShellGlobalData, WlrLayerShellHandler, WlrLayerShellState,
};

mod layer_surface;
mod shell;
mod surface_data;

pub use surface_data::*;

#[cfg(test)]
mod tests;
