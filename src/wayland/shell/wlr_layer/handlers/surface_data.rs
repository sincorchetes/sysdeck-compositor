// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The user data of a layer surface and the helpers to reach its state.

use super::*;

/*
 * layer_surface
 */

/// User data for wlr layer surface
#[derive(Debug)]
pub struct WlrLayerSurfaceUserData {
    pub(super) shell_data: WlrLayerShellState,
    // `LayerSurfaceAttributes` stored in the surface `data_map`, contains a
    // `ZwlrLayerSurfaceV1`. So this reference needs to be weak to avoid a
    // cycle.
    pub(super) wl_surface: Weak<wl_surface::WlSurface>,
    pub(super) alive_tracker: AliveTracker,
}

impl IsAlive for ZwlrLayerSurfaceV1 {
    #[inline]
    fn alive(&self) -> bool {
        let data: &WlrLayerSurfaceUserData = self.data().unwrap();
        data.alive_tracker.alive()
    }
}

pub(super) fn with_surface_pending_state<F, T>(
    layer_surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    f: F,
) -> Result<T, wayland_server::backend::InvalidId>
where
    F: FnOnce(&mut LayerSurfaceCachedState) -> T,
{
    let data = layer_surface.data::<WlrLayerSurfaceUserData>().unwrap();
    let surface = data.wl_surface.upgrade()?;
    Ok(compositor::with_states(&surface, |states| {
        f(states.cached_state.get::<LayerSurfaceCachedState>().pending())
    }))
}

pub fn make_surface_handle(
    resource: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
) -> Result<crate::wayland::shell::wlr_layer::LayerSurface, wayland_server::backend::InvalidId> {
    let data = resource.data::<WlrLayerSurfaceUserData>().unwrap();
    let wl_surface = data.wl_surface.upgrade()?;
    Ok(crate::wayland::shell::wlr_layer::LayerSurface {
        wl_surface,
        shell_surface: resource.clone(),
    })
}

/// The size a client asked for, or `None` when a side does not fit in an `i32`
pub(super) fn size_from_wire(
    width: u32,
    height: u32,
) -> Option<crate::utils::Size<i32, crate::utils::Logical>> {
    Some((i32::try_from(width).ok()?, i32::try_from(height).ok()?).into())
}
