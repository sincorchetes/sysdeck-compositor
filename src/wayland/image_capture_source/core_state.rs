// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The state and the handler of the image capture sources

use super::*;

// ============================================================================
// Core state and handler
// ============================================================================

/// Core state for image capture source handling.
///
/// This handles the [`ExtImageCaptureSourceV1`] resource itself. You must also
/// use [`OutputCaptureSourceState`] and/or [`ToplevelCaptureSourceState`] to
/// actually create sources.
#[derive(Debug, Default)]
pub struct ImageCaptureSourceState;

impl ImageCaptureSourceState {
    /// Create a new [`ImageCaptureSourceState`].
    pub fn new() -> Self {
        Self
    }
}

/// Core handler for image capture sources.
///
/// This is required by both [`OutputCaptureSourceHandler`] and
/// [`ToplevelCaptureSourceHandler`].
pub trait ImageCaptureSourceHandler:
    Dispatch<ExtImageCaptureSourceV1, ImageCaptureSourceData> + 'static
{
    /// Called when a capture source is destroyed.
    ///
    /// Use this to clean up any compositor-side state associated with the source.
    ///
    /// Note: Destruction might happen explicitly by the client, or implicitly
    /// when the client quits. In case of implicit destruction the order the
    /// callbacks are called in is undefined.
    fn source_destroyed(&mut self, source: ImageCaptureSource) {
        let _ = source;
    }
}

// Dispatch for the capture source resource
impl<D> Dispatch2<ExtImageCaptureSourceV1, D> for ImageCaptureSourceData
where
    D: ImageCaptureSourceHandler,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        _resource: &ExtImageCaptureSourceV1,
        request: ext_image_capture_source_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_image_capture_source_v1::Request::Destroy => {
                // Cleanup is handled in the `destroyed` callback
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        _resource: &ExtImageCaptureSourceV1,
    ) {
        self.source.mark_destroyed();
        state.source_destroyed(self.source.clone());
    }
}
