// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The output image capture source manager

use super::*;

// ============================================================================
// Output capture source manager
// ============================================================================

/// Data for the output capture source manager global.
#[allow(missing_debug_implementations)]
pub struct OutputCaptureSourceGlobalData {
    pub(super) filter: Box<dyn Fn(&Client) -> bool + Send + Sync>,
}

/// State for the output image capture source manager.
///
/// This binds the [`ExtOutputImageCaptureSourceManagerV1`] global, allowing
/// clients to create capture sources from outputs.
#[derive(Debug)]
pub struct OutputCaptureSourceState {
    pub(super) global: GlobalId,
}

impl OutputCaptureSourceState {
    /// Register the output capture source manager global.
    pub fn new<D>(display: &DisplayHandle) -> Self
    where
        D: OutputCaptureSourceHandler,
    {
        Self::new_with_filter::<D, _>(display, |_| true)
    }

    /// Register the output capture source manager global with a client filter.
    pub fn new_with_filter<D, F>(display: &DisplayHandle, filter: F) -> Self
    where
        D: OutputCaptureSourceHandler,
        F: Fn(&Client) -> bool + Send + Sync + 'static,
    {
        let global = display.create_global::<D, ExtOutputImageCaptureSourceManagerV1, _>(
            1,
            OutputCaptureSourceGlobalData {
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

/// Handler for output capture sources.
///
/// Implement this to enable output capture. Requires [`ImageCaptureSourceHandler`].
pub trait OutputCaptureSourceHandler:
    ImageCaptureSourceHandler
    + GlobalDispatch<ExtOutputImageCaptureSourceManagerV1, OutputCaptureSourceGlobalData>
    + Dispatch<ExtOutputImageCaptureSourceManagerV1, GlobalData>
{
    /// Returns a mutable reference to the [`OutputCaptureSourceState`].
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState;

    /// Called when a capture source is created from an output.
    ///
    /// Use [`ImageCaptureSource::user_data()`] to store your representation
    /// of this output.
    ///
    /// This method is **not** called if the output handle is invalid at the time the
    /// source was created.
    fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
        let _ = (source, output);
    }
}

impl<D> GlobalDispatch2<ExtOutputImageCaptureSourceManagerV1, D> for OutputCaptureSourceGlobalData
where
    D: OutputCaptureSourceHandler,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<ExtOutputImageCaptureSourceManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }

    fn can_view(&self, client: &Client) -> bool {
        (self.filter)(client)
    }
}

impl<D> Dispatch2<ExtOutputImageCaptureSourceManagerV1, D> for GlobalData
where
    D: OutputCaptureSourceHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        _resource: &ExtOutputImageCaptureSourceManagerV1,
        request: ext_output_image_capture_source_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_output_image_capture_source_manager_v1::Request::CreateSource { source, output } => {
                let output_inner = Output::from_resource(&output);

                let capture_source = ImageCaptureSource::new();

                let source_resource = data_init.init(
                    source,
                    ImageCaptureSourceData {
                        source: capture_source.clone(),
                    },
                );

                capture_source.add_instance(&source_resource);
                if let Some(output_inner) = output_inner {
                    state.output_source_created(capture_source, &output_inner);
                }
            }
            ext_output_image_capture_source_manager_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}
