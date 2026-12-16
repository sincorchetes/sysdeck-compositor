// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The pre-commit hook of a layer surface and its shell surface

use super::*;

impl LayerSurface {
    /// Handles the role specific commit error checking
    ///
    /// This should be called when the underlying WlSurface
    /// handles a wl_surface.commit request.
    pub(crate) fn pre_commit_hook<D: 'static>(
        _state: &mut D,
        _dh: &DisplayHandle,
        surface: &wl_surface::WlSurface,
    ) {
        let _span = trace_span!("layer-surface pre-commit", surface = %surface.id()).entered();

        compositor::with_states(surface, |states| {
            let mut role = states.data_map.get::<LayerSurfaceData>().unwrap().lock().unwrap();

            if !role.surface.is_alive() {
                return;
            }

            let mut guard_layer = states.cached_state.get::<LayerSurfaceCachedState>();
            let pending = guard_layer.pending();

            if pending.size.w == 0 && !pending.anchor.anchored_horizontally() {
                role.surface.post_error(
                    zwlr_layer_surface_v1::Error::InvalidSize,
                    "width 0 requested without setting left and right anchors",
                );
                return;
            }

            if pending.size.h == 0 && !pending.anchor.anchored_vertically() {
                role.surface.post_error(
                    zwlr_layer_surface_v1::Error::InvalidSize,
                    "height 0 requested without setting top and bottom anchors",
                );
                return;
            }

            if let Some(edge) = pending.exclusive_edge {
                if !pending.anchor.contains(edge) {
                    role.surface.post_error(
                        zwlr_layer_surface_v1::Error::InvalidExclusiveEdge,
                        "exclusive edge is not an anchor",
                    );
                    return;
                }
            }

            // The presence of last_acked always follows the buffer assignment because the
            // surface is not allowed to attach a buffer without acking the initial configure.
            let had_buffer_before = pending.last_acked.is_some();

            let mut guard_surface = states.cached_state.get::<SurfaceAttributes>();
            let has_buffer = match &guard_surface.pending().buffer {
                Some(BufferAssignment::NewBuffer(_)) => true,
                Some(BufferAssignment::Removed) => false,
                None => had_buffer_before,
            };
            // Need to check had_buffer_before in case the client attaches a null buffer for the
            // initial commit---we don't want to consider that as "got unmapped" and reset role.
            // Reproducer: waybar.
            let got_unmapped = had_buffer_before && !has_buffer;

            if has_buffer {
                let Some(last_acked) = role.last_acked else {
                    role.surface.post_error(
                        zwlr_layer_surface_v1::Error::InvalidSurfaceState,
                        "must ack the initial configure before attaching buffer",
                    );
                    return;
                };

                // The surface remains, or became mapped, track the last acked state.
                pending.last_acked = Some(last_acked);
            } else {
                // The surface remains, or became, unmapped, meaning that it's in the initial
                // configure stage.
                pending.last_acked = None;
            }

            if got_unmapped {
                trace!(
                    "got unmapped; resetting role and cached state; have {} pending configures",
                    role.pending_configures.len()
                );

                // All attributes are discarded when an xdg_surface is unmapped. Though, we keep
                // the list of pending configures because there's no way for a surface to tell
                // an in-flight configure apart from our next initial configure after unmapping.
                let pending_configures = std::mem::take(&mut role.pending_configures);
                role.reset();
                role.pending_configures = pending_configures;
                let layer = pending.layer;
                *guard_layer.pending() = LayerSurfaceCachedState {
                    layer,
                    ..Default::default()
                };
            }
        });
    }

    /// Access the underlying `zwlr_layer_surface_v1` of this layer surface
    ///
    pub fn shell_surface(&self) -> &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1 {
        &self.shell_surface
    }
}
