// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The GPU manager and the creation of renderers

use super::*;

/// Tracks available gpus from a given [`GraphicsApi`]
#[derive(Debug)]
pub struct GpuManager<A: GraphicsApi> {
    pub(super) api: A,
    pub(super) devices: Vec<A::Device>,
    pub(super) dmabuf_cache: HashMap<(DrmNode, DrmNode), Option<(bool, Dmabuf)>>,
    pub(super) span: tracing::Span,
}

impl<A: GraphicsApi> AsRef<A> for GpuManager<A> {
    fn as_ref(&self) -> &A {
        &self.api
    }
}

impl<A: GraphicsApi> AsMut<A> for GpuManager<A> {
    fn as_mut(&mut self) -> &mut A {
        &mut self.api
    }
}

impl<A: GraphicsApi> GpuManager<A> {
    /// Create a new [`GpuManager`] for a given [`GraphicsApi`].
    pub fn new(api: A) -> Result<GpuManager<A>, Error<A, A>> {
        let span = info_span!("renderer_multi", backend = A::identifier());

        let mut devices = Vec::new();
        api.enumerate(&mut devices).map_err(Error::RenderApiError)?;

        Ok(GpuManager {
            api,
            devices,
            dmabuf_cache: HashMap::new(),
            span,
        })
    }

    /// Get all devices enumerated by the API.
    pub fn devices(&mut self) -> Result<impl Iterator<Item = &A::Device>, A::Error> {
        if self.api.needs_enumeration() {
            self.api.enumerate(&mut self.devices)?;
        }
        Ok(self.devices.iter())
    }

    /// Get all devices enumerated by the API.
    pub fn devices_mut(&mut self) -> Result<impl Iterator<Item = &mut A::Device>, A::Error> {
        if self.api.needs_enumeration() {
            self.api.enumerate(&mut self.devices)?;
        }
        Ok(self.devices.iter_mut())
    }

    /// Clean up the texture caches of every device enumerated by the API.
    ///
    /// See [`Renderer::cleanup_texture_cache`]. Cleanup is best-effort: every device is attempted
    /// even if one of them fails, every failure is logged, and the first error is returned.
    #[profiling::function]
    pub fn cleanup_texture_cache(&mut self) -> Result<(), Error<A, A>> {
        let mut result = Ok(());
        for device in self.devices_mut().map_err(Error::RenderApiError)? {
            result = result.and(cleanup_device_texture_cache(device).map_err(Error::Render));
        }
        result
    }

    /// Drop all caches held by this manager and by every device enumerated by the API.
    ///
    /// See [`Renderer::invalidate_caches`]. Beyond the per-device caches this also drops the
    /// buffers cached for copying between a render- and a target-node.
    ///
    /// Invalidation is best-effort: every device is attempted even if one of them fails, every
    /// failure is logged, and the first error is returned.
    #[profiling::function]
    pub fn invalidate_caches(&mut self) -> Result<(), Error<A, A>> {
        self.dmabuf_cache.clear();

        let mut result = Ok(());
        for device in self.devices_mut().map_err(Error::RenderApiError)? {
            result = result.and(invalidate_device_caches(device).map_err(Error::Render));
        }
        result
    }
}
