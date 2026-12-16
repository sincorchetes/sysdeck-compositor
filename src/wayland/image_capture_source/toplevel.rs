// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The foreign toplevel image capture source manager

use super::*;

// ============================================================================
// Toplevel capture source manager
// ============================================================================

/// Data for the toplevel capture source manager global.
#[allow(missing_debug_implementations)]
pub struct ToplevelCaptureSourceGlobalData {
    pub(super) filter: Box<dyn Fn(&Client) -> bool + Send + Sync>,
}

/// State for the foreign toplevel image capture source manager.
///
/// This binds the [`ExtForeignToplevelImageCaptureSourceManagerV1`] global,
/// allowing clients to create capture sources from foreign toplevels.
///
/// This implementation uses Smithay's [`ForeignToplevelHandle`]. Compositors
/// with custom foreign-toplevel implementations should handle the global
/// themselves and use [`ImageCaptureSource::new()`] directly.
#[derive(Debug)]
pub struct ToplevelCaptureSourceState {
    pub(super) global: GlobalId,
}

impl ToplevelCaptureSourceState {
    /// Register the toplevel capture source manager global.
    pub fn new<D>(display: &DisplayHandle) -> Self
    where
        D: ToplevelCaptureSourceHandler,
    {
        Self::new_with_filter::<D, _>(display, |_| true)
    }

    /// Register the toplevel capture source manager global with a client filter.
    pub fn new_with_filter<D, F>(display: &DisplayHandle, filter: F) -> Self
    where
        D: ToplevelCaptureSourceHandler,
        F: Fn(&Client) -> bool + Send + Sync + 'static,
    {
        let global = display.create_global::<D, ExtForeignToplevelImageCaptureSourceManagerV1, _>(
            1,
            ToplevelCaptureSourceGlobalData {
                filter: Box::new(filter),
            },
        );

        Self { global }
    }

    /// Get the [`GlobalId`] of this manager.
    pub fn global(&self) -> GlobalId {
        self.global.clone()
    }
}

/// Handler for toplevel capture sources.
///
/// Implement this to enable toplevel capture using Smithay's
/// [`ForeignToplevelHandle`]. Requires [`ImageCaptureSourceHandler`].
///
/// Compositors with custom foreign-toplevel implementations should NOT use
/// this. Instead, handle the protocol directly and use [`ImageCaptureSource::new()`].
pub trait ToplevelCaptureSourceHandler:
    ImageCaptureSourceHandler
    + GlobalDispatch<ExtForeignToplevelImageCaptureSourceManagerV1, ToplevelCaptureSourceGlobalData>
    + Dispatch<ExtForeignToplevelImageCaptureSourceManagerV1, GlobalData>
{
    /// Returns a mutable reference to the [`ToplevelCaptureSourceState`].
    fn toplevel_capture_source_state(&mut self) -> &mut ToplevelCaptureSourceState;

    /// Called when a capture source is created from a foreign toplevel.
    ///
    /// Use [`ImageCaptureSource::user_data()`] to store your representation
    /// of this toplevel.
    ///
    /// This method is **not** called if the toplevel handle is invalid at the time the
    /// source was created.
    fn toplevel_source_created(&mut self, source: ImageCaptureSource, toplevel: ForeignToplevelHandle) {
        let _ = (source, toplevel);
    }
}

impl<D> GlobalDispatch2<ExtForeignToplevelImageCaptureSourceManagerV1, D> for ToplevelCaptureSourceGlobalData
where
    D: ToplevelCaptureSourceHandler,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<ExtForeignToplevelImageCaptureSourceManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }

    fn can_view(&self, client: &Client) -> bool {
        (self.filter)(client)
    }
}

impl<D> Dispatch2<ExtForeignToplevelImageCaptureSourceManagerV1, D> for GlobalData
where
    D: ToplevelCaptureSourceHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        _resource: &ExtForeignToplevelImageCaptureSourceManagerV1,
        request: ext_foreign_toplevel_image_capture_source_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_foreign_toplevel_image_capture_source_manager_v1::Request::CreateSource {
                source,
                toplevel_handle,
            } => {
                let handle = ForeignToplevelHandle::from_resource(&toplevel_handle);

                let capture_source = ImageCaptureSource::new();

                let source_resource = data_init.init(
                    source,
                    ImageCaptureSourceData {
                        source: capture_source.clone(),
                    },
                );

                capture_source.add_instance(&source_resource);
                if let Some(handle) = handle {
                    state.toplevel_source_created(capture_source, handle);
                }
            }
            ext_foreign_toplevel_image_capture_source_manager_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}
