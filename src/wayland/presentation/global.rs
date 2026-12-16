// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The wp_presentation global and its dispatch.

use super::*;

/// State of the wp_presentation global
#[derive(Debug)]
pub struct PresentationState {
    pub(super) global: GlobalId,
}

impl PresentationState {
    /// Create new [`WpPresentation`](wp_presentation::WpPresentation) global.
    ///
    /// It returns the presentation state, which you can drop to remove these global from
    /// the event loop in the future.
    pub fn new<D>(display: &DisplayHandle, clk_id: u32) -> Self
    where
        D: GlobalDispatch<wp_presentation::WpPresentation, PresentationData>
            + Dispatch<wp_presentation::WpPresentation, PresentationData>
            + Dispatch<wp_presentation_feedback::WpPresentationFeedback, GlobalData>
            + 'static,
    {
        PresentationState {
            global: display
                .create_global::<D, wp_presentation::WpPresentation, _>(2, PresentationData { clk_id }),
        }
    }

    /// Returns the presentation global.
    pub fn global(&self) -> GlobalId {
        self.global.clone()
    }
}

#[doc(hidden)]
#[derive(Copy, Clone, Debug)]
pub struct PresentationData {
    pub(super) clk_id: u32,
}

impl<D> GlobalDispatch2<wp_presentation::WpPresentation, D> for PresentationData
where
    D: Dispatch<wp_presentation::WpPresentation, PresentationData>,
    D: Dispatch<wp_presentation_feedback::WpPresentationFeedback, GlobalData>,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: wayland_server::New<wp_presentation::WpPresentation>,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        let interface = data_init.init(resource, *self);
        interface.clock_id(self.clk_id);
    }
}

impl<D> Dispatch2<wp_presentation::WpPresentation, D> for PresentationData
where
    D: Dispatch<wp_presentation_feedback::WpPresentationFeedback, GlobalData>,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        _resource: &wp_presentation::WpPresentation,
        request: <wp_presentation::WpPresentation as Resource>::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        match request {
            wp_presentation::Request::Feedback { surface, callback } => {
                let callback = data_init.init(callback, GlobalData);

                // TODO: Is there a better way to store the surface?
                with_states(&surface, |states| {
                    states
                        .cached_state
                        .get::<PresentationFeedbackCachedState>()
                        .pending()
                        .add_callback(&surface, self.clk_id, callback);
                });
            }
            wp_presentation::Request::Destroy => {
                // All is already handled by our destructor
            }
            _ => unreachable!(),
        }
    }
}

impl<D> Dispatch2<wp_presentation_feedback::WpPresentationFeedback, D> for GlobalData {
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        _resource: &wp_presentation_feedback::WpPresentationFeedback,
        _request: <wp_presentation_feedback::WpPresentationFeedback as Resource>::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        // wp_presentation_feedback currently has no requests
    }
}
