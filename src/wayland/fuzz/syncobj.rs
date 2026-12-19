// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the tests of explicit sync need from the compositor: its device, its timelines and the points
//! a surface holds

use wayland_server::protocol::wl_surface::WlSurface;

use super::client::FuzzClient;
use crate::{
    backend::drm::DrmDeviceFd,
    wayland::{compositor::with_states, drm_syncobj::DrmSyncobjCachedState},
};

/// The points of a surface that the compositor has not applied yet
#[cfg(test)]
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct SurfacePoints {
    pub(crate) pending_acquire: Option<u64>,
    pub(crate) pending_release: Option<u64>,
}

impl FuzzClient {
    /// The compositor imports and waits on timelines with `device` from now on
    #[cfg(test)]
    pub(crate) fn use_syncobj_device(&mut self, device: DrmDeviceFd) {
        self.state.shells.syncobj.update_device(device);
    }

    /// The compositor lets go of its device, as it does while it looks for a new one
    #[cfg(test)]
    pub(crate) fn close_syncobj_device(&mut self) {
        drop(self.state.shells.syncobj.close_device());
    }

    /// The compositor lets go of its device and takes `device` through the guard it got
    #[cfg(test)]
    pub(crate) fn replace_syncobj_device(&mut self, device: DrmDeviceFd) {
        self.state.shells.syncobj.close_device().update_device(device);
    }

    /// How many timelines the state of the protocol lists
    #[cfg(test)]
    pub(crate) fn listed_timelines(&self) -> usize {
        self.state.shells.syncobj.known_timeline_count()
    }

    /// How many timelines clients imported and destroyed, as the compositor was told
    #[cfg(test)]
    pub(crate) fn timeline_calls(&self) -> (usize, usize) {
        (
            self.state.shells.timelines_imported,
            self.state.shells.timelines_destroyed,
        )
    }

    /// The points the surface `id` holds, waiting for a commit
    #[cfg(test)]
    pub(crate) fn surface_points(&self, id: u32) -> SurfacePoints {
        let surface = self.resource::<WlSurface>(id);
        with_states(&surface, |states| {
            let mut cached = states.cached_state.get::<DrmSyncobjCachedState>();
            let of = |point: &Option<crate::wayland::drm_syncobj::DrmSyncPoint>| {
                point.as_ref().map(|point| point.point())
            };
            let pending = cached.pending();
            SurfacePoints {
                pending_acquire: of(&pending.acquire_point),
                pending_release: of(&pending.release_point),
            }
        })
    }
}
