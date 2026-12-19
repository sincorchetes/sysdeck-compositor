// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The layer shell, and the timelines of explicit sync

use std::fs::File;

use wayland_protocols::wp::linux_drm_syncobj::v1::server::wp_linux_drm_syncobj_timeline_v1::WpLinuxDrmSyncobjTimelineV1;
use wayland_server::{
    DisplayHandle,
    protocol::{wl_output::WlOutput, wl_surface::WlSurface},
};

use super::state::FuzzState;
use crate::{
    backend::{drm::DrmDeviceFd, renderer::utils::on_commit_buffer_handler},
    desktop::{LayerSurface as DesktopLayerSurface, WindowSurfaceType, layer_map_for_output},
    output::Output,
    utils::DeviceFd,
    wayland::{
        compositor::with_states,
        drm_syncobj::{DrmSyncobjHandler, DrmSyncobjState},
        shell::wlr_layer::{Layer, LayerSurface, LayerSurfaceData, WlrLayerShellHandler, WlrLayerShellState},
    },
};

/// What the compositor keeps for these protocols
pub(super) struct Shells {
    layer: WlrLayerShellState,
    pub(super) syncobj: DrmSyncobjState,
    pub(super) timelines_imported: usize,
    pub(super) timelines_destroyed: usize,
    /// Whether the buffer of a commit is kept for the renderer, as a compositor that draws does
    pub(super) keeps_buffers: bool,
    /// Whether the layer surfaces of clients are mapped on the output, as a window manager does
    pub(super) map_layers: bool,
    /// The layer surfaces that were mapped on the output
    pub(super) layers: Vec<DesktopLayerSurface>,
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
            timelines_imported: 0,
            timelines_destroyed: 0,
            keeps_buffers: false,
            map_layers: false,
            layers: Vec::new(),
        }
    }
}

impl Shells {
    /// What a window manager does when a layer surface commits: answers the first commit with the
    /// first configure, and arranges the layers again
    pub(super) fn layer_committed(&self, output: &Output, surface: &WlSurface) {
        if self.keeps_buffers || self.map_layers {
            on_commit_buffer_handler::<FuzzState>(surface);
        }
        if !self.map_layers {
            return;
        }
        let mut map = layer_map_for_output(output);
        let Some(layer) = map
            .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
            .cloned()
        else {
            return;
        };
        let configured = with_states(surface, |states| {
            states
                .data_map
                .get::<LayerSurfaceData>()
                .is_some_and(|data| data.lock().unwrap().initial_configure_sent)
        });
        if !configured {
            layer.layer_surface().send_configure();
        }
        map.arrange();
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
        namespace: String,
    ) {
        if self.shells.map_layers {
            // what a window manager does: maps the layer on the output, which arranges it
            let layer = DesktopLayerSurface::new(surface, namespace);
            let output = self.input.output.clone();
            let _ = layer_map_for_output(&output).map_layer(&layer);
            self.shells.layers.push(layer);
            return;
        }
        // what a compositor does: sizes the surface for the client
        surface.with_pending_state(|state| state.size = Some((800, 32).into()));
        surface.send_configure();
    }
}

impl DrmSyncobjHandler for FuzzState {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        Some(&mut self.shells.syncobj)
    }

    fn timeline_imported(&mut self, _timeline: &WpLinuxDrmSyncobjTimelineV1) {
        self.shells.timelines_imported += 1;
    }

    fn timeline_destroyed(&mut self, _timeline: &WpLinuxDrmSyncobjTimelineV1) {
        self.shells.timelines_destroyed += 1;
    }
}
