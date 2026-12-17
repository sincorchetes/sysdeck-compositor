// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The layer shell, and the timelines of explicit sync

use std::fs::File;

use wayland_server::{DisplayHandle, protocol::wl_output::WlOutput};

use super::state::FuzzState;
use crate::{
    backend::drm::DrmDeviceFd,
    utils::DeviceFd,
    wayland::{
        drm_syncobj::{DrmSyncobjHandler, DrmSyncobjState},
        shell::wlr_layer::{Layer, LayerSurface, WlrLayerShellHandler, WlrLayerShellState},
    },
};

/// What the compositor keeps for these protocols
pub(super) struct Shells {
    layer: WlrLayerShellState,
    syncobj: DrmSyncobjState,
}

impl Shells {
    pub(super) fn new(display: &DisplayHandle) -> Self {
        // There is no GPU in a test: a file that is not a DRM device stands for it, so that what a client
        // sends is checked and the import of the timeline fails the way it does when the kernel refuses.
        let not_a_drm_device = File::open("/dev/null").expect("/dev/null opens");
        let device = DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(not_a_drm_device)));
        Self {
            layer: WlrLayerShellState::new::<FuzzState>(display),
            syncobj: DrmSyncobjState::new::<FuzzState>(display, device),
        }
    }
}

impl WlrLayerShellHandler for FuzzState {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.shells.layer
    }

    fn new_layer_surface(
        &mut self,
        surface: LayerSurface,
        _output: Option<WlOutput>,
        _layer: Layer,
        _namespace: String,
    ) {
        // what a compositor does: sizes the surface for the client
        surface.with_pending_state(|state| state.size = Some((800, 32).into()));
        surface.send_configure();
    }
}

impl DrmSyncobjHandler for FuzzState {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        Some(&mut self.shells.syncobj)
    }
}
