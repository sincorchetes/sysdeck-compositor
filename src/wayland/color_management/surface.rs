// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_color_management_surface_v1` and its feedback object

use std::sync::Mutex;

use wayland_protocols::wp::color_management::v1::server::{
    wp_color_management_surface_feedback_v1::{self, WpColorManagementSurfaceFeedbackV1},
    wp_color_management_surface_v1::{self, WpColorManagementSurfaceV1},
    wp_color_manager_v1::RenderIntent,
    wp_image_description_v1::WpImageDescriptionV1,
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource, WEnum, Weak, protocol::wl_surface::WlSurface,
};

use super::{
    ColorManagementHandler, ImageDescription, SurfaceDescription,
    manager::{ImageDescriptionData, SurfaceMark, init_ready, ready_description},
};
use crate::wayland::{Dispatch2, compositor, compositor::Cacheable};

/// What a client set as the description of a surface, double buffered with the surface
///
/// Read it from the `commit` handler of the compositor:
///
/// ```no_run
/// use sysdeck_compositor::wayland::{compositor, color_management::ColorSurfaceCachedState};
///
/// # let wl_surface: wayland_server::protocol::wl_surface::WlSurface = todo!();
/// compositor::with_states(&wl_surface, |states| {
///     let mut guard = states.cached_state.get::<ColorSurfaceCachedState>();
///     let described = guard.current().description();
///     dbg!(described);
/// });
/// ```
#[derive(Debug, Clone, Default)]
pub struct ColorSurfaceCachedState {
    description: SurfaceDescription,
}

impl ColorSurfaceCachedState {
    /// The description the client set, or `None` if it has not set one (or unset it)
    pub fn description(&self) -> Option<&ImageDescription> {
        self.description.as_deref()
    }
}

impl Cacheable for ColorSurfaceCachedState {
    fn commit(&mut self, _dh: &wayland_server::DisplayHandle) -> Self {
        self.clone()
    }

    fn merge_into(self, into: &mut Self, _dh: &wayland_server::DisplayHandle) {
        *into = self;
    }
}

/// User data of a [`WpColorManagementSurfaceV1`]
#[derive(Debug)]
pub struct SurfaceData(Mutex<Weak<WlSurface>>);

impl SurfaceData {
    pub(crate) fn new(surface: &WlSurface) -> Self {
        Self(Mutex::new(surface.downgrade()))
    }

    fn surface(&self) -> Option<WlSurface> {
        self.0.lock().unwrap().upgrade().ok()
    }
}

impl<D> Dispatch2<WpColorManagementSurfaceV1, D> for SurfaceData
where
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _: &Client,
        object: &WpColorManagementSurfaceV1,
        request: wp_color_management_surface_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_color_management_surface_v1::Request::Destroy => self.unset(),
            wp_color_management_surface_v1::Request::SetImageDescription {
                image_description,
                render_intent,
            } => {
                let Some(surface) = self.surface() else {
                    object.post_error(
                        wp_color_management_surface_v1::Error::Inert,
                        "the surface is gone",
                    );
                    return;
                };
                if !matches!(render_intent, WEnum::Value(RenderIntent::Perceptual)) {
                    object.post_error(
                        wp_color_management_surface_v1::Error::RenderIntent,
                        "the render intent is not supported",
                    );
                    return;
                }
                let Some(description) = ready_description(&image_description) else {
                    return;
                };
                set_pending(&surface, Some(description));
            }
            wp_color_management_surface_v1::Request::UnsetImageDescription => {
                if self.surface().is_none() {
                    object.post_error(
                        wp_color_management_surface_v1::Error::Inert,
                        "the surface is gone",
                    );
                    return;
                }
                self.unset();
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        _state: &mut D,
        _client: wayland_server::backend::ClientId,
        _object: &WpColorManagementSurfaceV1,
    ) {
        self.unset();
        if let Some(surface) = self.surface() {
            compositor::with_states(&surface, |states| {
                if let Some(mark) = states.data_map.get::<SurfaceMark>() {
                    mark.release();
                }
            });
        }
    }
}

impl SurfaceData {
    /// Takes the description off the surface, with the double buffering of a commit
    fn unset(&self) {
        if let Some(surface) = self.surface() {
            set_pending(&surface, None);
        }
    }
}

fn set_pending(surface: &WlSurface, description: SurfaceDescription) {
    compositor::with_states(surface, |states| {
        states
            .cached_state
            .get::<ColorSurfaceCachedState>()
            .pending()
            .description = description;
    });
}

/// User data of a [`WpColorManagementSurfaceFeedbackV1`]
#[derive(Debug)]
pub struct FeedbackData(Weak<WlSurface>);

impl FeedbackData {
    pub(crate) fn new(surface: &WlSurface) -> Self {
        Self(surface.downgrade())
    }

    /// The surface the object is about, unless it is gone
    pub fn surface(&self) -> Option<WlSurface> {
        self.0.upgrade().ok()
    }
}

/// Tells a feedback object that the preferred description changed
pub(crate) fn send_preferred_changed(
    feedback: &WpColorManagementSurfaceFeedbackV1,
    preferred: &ImageDescription,
) {
    if feedback.version() >= 2 {
        let identity = preferred.identity();
        feedback.preferred_changed2((identity >> 32) as u32, identity as u32);
    } else {
        feedback.preferred_changed(preferred.identity_32());
    }
}

impl<D> Dispatch2<WpColorManagementSurfaceFeedbackV1, D> for FeedbackData
where
    D: ColorManagementHandler + Dispatch<WpImageDescriptionV1, ImageDescriptionData> + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _: &Client,
        object: &WpColorManagementSurfaceFeedbackV1,
        request: wp_color_management_surface_feedback_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_color_management_surface_feedback_v1::Request::Destroy => {}
            wp_color_management_surface_feedback_v1::Request::GetPreferred { image_description }
            | wp_color_management_surface_feedback_v1::Request::GetPreferredParametric {
                image_description,
            } => {
                let Some(surface) = self.surface() else {
                    object.post_error(
                        wp_color_management_surface_feedback_v1::Error::Inert,
                        "the surface is gone",
                    );
                    return;
                };
                let preferred = state.preferred_image_description(&surface);
                init_ready(data_init, image_description, preferred, true);
            }
            _ => unreachable!(),
        }
    }
}
