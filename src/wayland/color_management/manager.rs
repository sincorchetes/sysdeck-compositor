// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The global, and the image description objects it hands out

use std::sync::Arc;

use wayland_protocols::wp::color_management::v1::server::{
    wp_color_management_output_v1::WpColorManagementOutputV1,
    wp_color_management_surface_feedback_v1::WpColorManagementSurfaceFeedbackV1,
    wp_color_management_surface_v1::WpColorManagementSurfaceV1,
    wp_color_manager_v1::{self, Feature, RenderIntent, WpColorManagerV1},
    wp_image_description_creator_icc_v1::WpImageDescriptionCreatorIccV1,
    wp_image_description_creator_params_v1::WpImageDescriptionCreatorParamsV1,
    wp_image_description_info_v1::WpImageDescriptionInfoV1,
    wp_image_description_v1::{self, Cause, WpImageDescriptionV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, New, Resource, protocol::wl_surface::WlSurface,
};

use super::{
    ColorManagementHandler, FeedbackData, ImageDescription, OutputData, SurfaceData, creator::CreatorData,
    transfer_for_version,
};
use crate::{
    output::Output,
    wayland::{Dispatch2, GlobalData, GlobalDispatch2, compositor},
};

/// User data of a [`WpImageDescriptionV1`]
#[derive(Debug)]
pub struct ImageDescriptionData {
    /// What it describes; `None` once it failed
    description: Option<Arc<ImageDescription>>,
    /// Whether the client may ask for its information (only the ones the compositor made)
    information_allowed: bool,
}

impl ImageDescriptionData {
    pub(crate) fn ready(description: ImageDescription, information_allowed: bool) -> Self {
        Self {
            description: Some(Arc::new(description)),
            information_allowed,
        }
    }

    pub(crate) fn failed() -> Self {
        Self {
            description: None,
            information_allowed: false,
        }
    }

    /// What the object describes, or `None` if it failed
    pub fn description(&self) -> Option<&Arc<ImageDescription>> {
        self.description.as_ref()
    }
}

/// Makes a ready image description object and tells the client it is
pub(crate) fn init_ready<D>(
    data_init: &mut DataInit<'_, D>,
    id: New<WpImageDescriptionV1>,
    description: ImageDescription,
    information_allowed: bool,
) -> WpImageDescriptionV1
where
    D: Dispatch<WpImageDescriptionV1, ImageDescriptionData> + 'static,
{
    let object = data_init.init(id, ImageDescriptionData::ready(description, information_allowed));
    if object.version() >= 2 {
        let identity = description.identity();
        object.ready2((identity >> 32) as u32, identity as u32);
    } else {
        object.ready(description.identity_32());
    }
    object
}

/// Makes an image description object that failed and tells the client why
pub(crate) fn init_failed<D>(
    data_init: &mut DataInit<'_, D>,
    id: New<WpImageDescriptionV1>,
    cause: Cause,
    message: &str,
) where
    D: Dispatch<WpImageDescriptionV1, ImageDescriptionData> + 'static,
{
    data_init
        .init(id, ImageDescriptionData::failed())
        .failed(cause, message.to_owned());
}

impl<D> GlobalDispatch2<WpColorManagerV1, D> for GlobalData
where
    D: Dispatch<WpColorManagerV1, GlobalData> + ColorManagementHandler + 'static,
{
    fn bind(
        &self,
        state: &mut D,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WpColorManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        let manager = data_init.init(resource, GlobalData);
        let version = manager.version();
        let supported = state.color_management_state().supported();
        manager.supported_intent(RenderIntent::Perceptual);
        manager.supported_feature(Feature::Parametric);
        for transfer in &supported.transfers {
            manager.supported_tf_named(transfer_for_version(*transfer, version));
        }
        for primaries in &supported.primaries {
            manager.supported_primaries_named(*primaries);
        }
        manager.done();
    }
}

impl<D> Dispatch2<WpColorManagerV1, D> for GlobalData
where
    D: ColorManagementHandler
        + Dispatch<WpColorManagementOutputV1, OutputData>
        + Dispatch<WpColorManagementSurfaceV1, SurfaceData>
        + Dispatch<WpColorManagementSurfaceFeedbackV1, FeedbackData>
        + Dispatch<WpImageDescriptionCreatorParamsV1, CreatorData>
        + Dispatch<WpImageDescriptionCreatorIccV1, GlobalData>
        + Dispatch<WpImageDescriptionV1, ImageDescriptionData>
        + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _: &Client,
        manager: &WpColorManagerV1,
        request: wp_color_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_color_manager_v1::Request::Destroy => {}
            wp_color_manager_v1::Request::GetOutput { id, output } => {
                let output = Output::from_resource(&output);
                let object = data_init.init(id, OutputData::new(output));
                state.color_management_state().watch_output(&object);
            }
            wp_color_manager_v1::Request::GetSurface { id, surface } => {
                get_surface(manager, id, surface, data_init);
            }
            wp_color_manager_v1::Request::GetSurfaceFeedback { id, surface } => {
                let object = data_init.init(id, FeedbackData::new(&surface));
                state.color_management_state().watch_preferred(&object);
            }
            wp_color_manager_v1::Request::CreateParametricCreator { obj } => {
                data_init.init(obj, CreatorData::default());
            }
            wp_color_manager_v1::Request::CreateIccCreator { obj } => {
                manager.post_error(
                    wp_color_manager_v1::Error::UnsupportedFeature,
                    "ICC profiles are not supported",
                );
                data_init.init(obj, GlobalData);
            }
            wp_color_manager_v1::Request::CreateWindowsScrgb { image_description } => {
                manager.post_error(
                    wp_color_manager_v1::Error::UnsupportedFeature,
                    "the Windows scRGB description is not supported",
                );
                init_failed(
                    data_init,
                    image_description,
                    Cause::Unsupported,
                    "the Windows scRGB description is not supported",
                );
            }
            // The only objects a reference could come from are not offered by this module
            wp_color_manager_v1::Request::GetImageDescription {
                image_description, ..
            } => {
                init_failed(
                    data_init,
                    image_description,
                    Cause::Unsupported,
                    "image description references are not supported",
                );
            }
            _ => unreachable!(),
        }
    }
}

fn get_surface<D>(
    manager: &WpColorManagerV1,
    id: New<WpColorManagementSurfaceV1>,
    surface: WlSurface,
    data_init: &mut DataInit<'_, D>,
) where
    D: Dispatch<WpColorManagementSurfaceV1, SurfaceData> + 'static,
{
    let already_taken = compositor::with_states(&surface, |states| {
        states.data_map.insert_if_missing_threadsafe(SurfaceMark::default);
        let mark = states.data_map.get::<SurfaceMark>().unwrap();
        mark.take()
    });
    if already_taken {
        manager.post_error(
            wp_color_manager_v1::Error::SurfaceExists,
            "the surface already has a color management object",
        );
    } else {
        data_init.init(id, SurfaceData::new(&surface));
    }
}

/// Marks a `wl_surface` that has a color management object
#[derive(Debug, Default)]
pub(crate) struct SurfaceMark(std::sync::atomic::AtomicBool);

impl SurfaceMark {
    /// Takes the mark; true if it was already taken
    fn take(&self) -> bool {
        self.0.swap(true, std::sync::atomic::Ordering::AcqRel)
    }

    pub(crate) fn release(&self) {
        self.0.store(false, std::sync::atomic::Ordering::Release);
    }
}

impl<D> Dispatch2<WpImageDescriptionV1, D> for ImageDescriptionData
where
    D: ColorManagementHandler + Dispatch<WpImageDescriptionInfoV1, GlobalData> + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _: &Client,
        object: &WpImageDescriptionV1,
        request: wp_image_description_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_image_description_v1::Request::Destroy => {}
            wp_image_description_v1::Request::GetInformation { information } => {
                let Some(description) = self.description.as_ref() else {
                    object.post_error(
                        wp_image_description_v1::Error::NotReady,
                        "the image description is not ready",
                    );
                    return;
                };
                if !self.information_allowed {
                    object.post_error(
                        wp_image_description_v1::Error::NoInformation,
                        "the information of this image description cannot be asked for",
                    );
                    return;
                }
                let info = data_init.init(information, GlobalData);
                // Its last event destroys it, which cannot be done before it has its user data.
                if !state
                    .color_management_state()
                    .queue_information(info, **description, object.version())
                {
                    object.post_error(
                        wp_image_description_v1::Error::NoInformation,
                        "too many answers are waiting for this client",
                    );
                }
            }
            _ => unreachable!(),
        }
    }
}

/// The description an object stands for, or the protocol error if it is not ready
pub(crate) fn ready_description(object: &WpImageDescriptionV1) -> Option<Arc<ImageDescription>> {
    let description = object
        .data::<ImageDescriptionData>()
        .and_then(|data| data.description.clone());
    if description.is_none() {
        object.post_error(
            wp_image_description_v1::Error::NotReady,
            "the image description is not ready",
        );
    }
    description
}
