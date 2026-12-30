// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Implementation of the `wp_color_management_v1` protocol
//!
//! The protocol lets a client learn the color properties of an output and of the
//! surface it draws on (their *image descriptions*), and tell the compositor how
//! the pixels of a surface are encoded.
//!
//! This module is the mechanism only: it keeps the objects, checks what the clients
//! send and answers what they ask. **Which description an output or a surface has,
//! and what to do with the one a client sets, is the policy of the compositor**,
//! given through [`ColorManagementHandler`].
//!
//! A compositor must call [`ColorManagementState::flush_information`] after each dispatch of its
//! clients: the answers to `get_information` are sent there.
//!
//! The module does not transform any color. A compositor that does not transform
//! should advertise, through [`Supported`], only what it shows right already, so that
//! no client sends content that would then be shown wrong. The features of the
//! protocol that carry arbitrary parameters (ICC files, custom primaries, power curves
//! and luminances set by the client, mastering display data) are not implemented and
//! are not advertised: a client that uses one gets the protocol error the specification
//! defines for a feature that is not supported.
//!
//! ```no_run
//! use sysdeck_compositor::output::Output;
//! use sysdeck_compositor::wayland::color_management::{
//!     ColorManagementHandler, ColorManagementState, ImageDescription, Supported,
//! };
//! use wayland_server::protocol::wl_surface::WlSurface;
//!
//! struct State { color_management: ColorManagementState }
//!
//! impl ColorManagementHandler for State {
//!     fn color_management_state(&mut self) -> &mut ColorManagementState {
//!         &mut self.color_management
//!     }
//!     fn output_image_description(&mut self, _output: &Output) -> ImageDescription {
//!         ImageDescription::srgb()
//!     }
//!     fn preferred_image_description(&mut self, _surface: &WlSurface) -> ImageDescription {
//!         ImageDescription::srgb()
//!     }
//! }
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//!
//! let display = wayland_server::Display::<State>::new().unwrap();
//! let state = State {
//!     color_management: ColorManagementState::new::<State>(&display.handle(), Supported::default()),
//! };
//! ```

use std::sync::Arc;

use wayland_protocols::wp::color_management::v1::server::{
    wp_color_management_output_v1::WpColorManagementOutputV1,
    wp_color_management_surface_feedback_v1::WpColorManagementSurfaceFeedbackV1,
    wp_color_manager_v1::{Primaries, TransferFunction, WpColorManagerV1},
    wp_image_description_info_v1::WpImageDescriptionInfoV1,
};
use wayland_server::{
    DisplayHandle, GlobalDispatch, Resource, Weak, backend::GlobalId, protocol::wl_surface::WlSurface,
};

use super::GlobalData;
use crate::output::Output;
use watchers::Watchers;

mod color_space;
mod creator;
mod description;
mod luminance;
mod manager;
mod output;
mod surface;
mod watchers;

pub use creator::CreatorData;
pub(crate) use description::transfer_for_version;
pub use description::{Chromaticities, ImageDescription, named_chromaticities};
pub use luminance::Luminance;
pub use manager::ImageDescriptionData;
pub use output::OutputData;
pub use surface::{ColorSurfaceCachedState, FeedbackData, SurfaceData};

/// The most answers of `get_information` of one client that wait for
/// [`ColorManagementState::flush_information`]; one client cannot make the others' requests fail
const MOST_WAITING: usize = 64;

/// Whether `owner` already has [`MOST_WAITING`] answers among those of `owners`
fn client_is_full<T: PartialEq>(owners: impl Iterator<Item = T>, owner: &T) -> bool {
    owners.filter(|waiting| waiting == owner).count() >= MOST_WAITING
}

#[cfg(test)]
mod waiting_tests {
    use super::{MOST_WAITING, client_is_full};

    #[test]
    fn a_client_below_the_cap_may_queue() {
        let owners = std::iter::repeat_n(1, MOST_WAITING - 1);
        assert!(!client_is_full(owners, &1));
    }

    #[test]
    fn a_client_at_the_cap_may_not_queue() {
        let owners = std::iter::repeat_n(1, MOST_WAITING);
        assert!(client_is_full(owners, &1));
    }

    #[test]
    fn the_answers_of_another_client_do_not_count() {
        let owners = std::iter::repeat_n(2, MOST_WAITING * 4);
        assert!(!client_is_full(owners, &1));
    }
}

/// The highest version of the protocol this module speaks
pub const VERSION: u32 = 2;

/// What the compositor can honor, and therefore announces to the clients
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supported {
    /// The named transfer functions a client may use to describe its content
    ///
    /// Give the version 2 names ([`TransferFunction::CompoundPower24`] for sRGB);
    /// the clients of version 1 are told the names they know.
    pub transfers: Vec<TransferFunction>,
    /// The named primaries a client may use to describe its content
    pub primaries: Vec<Primaries>,
}

impl Default for Supported {
    /// sRGB content, on a plain 2.2 gamma or on the sRGB curve
    fn default() -> Self {
        Self {
            transfers: vec![TransferFunction::Gamma22, TransferFunction::CompoundPower24],
            primaries: vec![Primaries::Srgb],
        }
    }
}

/// Delegate type for the [`WpColorManagerV1`] global
#[derive(Debug)]
pub struct ColorManagementState {
    global: GlobalId,
    supported: Supported,
    outputs: Watchers<Weak<WpColorManagementOutputV1>>,
    feedbacks: Watchers<Weak<WpColorManagementSurfaceFeedbackV1>>,
    informations: Vec<(WpImageDescriptionInfoV1, ImageDescription, u32)>,
}

impl ColorManagementState {
    /// Registers the [`WpColorManagerV1`] global
    pub fn new<D>(display: &DisplayHandle, supported: Supported) -> Self
    where
        D: GlobalDispatch<WpColorManagerV1, GlobalData> + 'static,
    {
        Self {
            global: display.create_global::<D, WpColorManagerV1, _>(VERSION, GlobalData),
            supported,
            outputs: Watchers::default(),
            feedbacks: Watchers::default(),
            informations: Vec::new(),
        }
    }

    /// The id of the global
    pub fn global(&self) -> GlobalId {
        self.global.clone()
    }

    /// What this state announces to the clients
    pub fn supported(&self) -> &Supported {
        &self.supported
    }

    /// Changes what is announced and accepted from now on, for example when an HDR output appears
    ///
    /// A client is told what is supported when it binds the manager, so the clients that already
    /// did keep what they were told; the new set decides what any client may describe its content
    /// with, from the next request on.
    pub fn set_supported(&mut self, supported: Supported) {
        self.supported = supported;
    }

    /// Sends the information that clients asked for with `get_information`
    ///
    /// The last event of that object destroys it, which the backend cannot do while the request
    /// that created it is still being handled; so the answers wait here. **Call it right after
    /// dispatching the clients**, before flushing them, or the clients never get `done`.
    pub fn flush_information(&mut self) {
        for (info, description, version) in std::mem::take(&mut self.informations) {
            description.describe(&info, version);
        }
    }

    /// Queues an answer for [`Self::flush_information`]; false if too many are waiting
    pub(crate) fn queue_information(
        &mut self,
        info: WpImageDescriptionInfoV1,
        description: ImageDescription,
        version: u32,
    ) -> bool {
        let owner = info.client().map(|client| client.id());
        let owners = self
            .informations
            .iter()
            .map(|(info, ..)| info.client().map(|c| c.id()));
        if client_is_full(owners, &owner) {
            return false;
        }
        self.informations.push((info, description, version));
        true
    }

    /// Tells the clients that watch `output` that its description changed
    ///
    /// Call it when the description [`ColorManagementHandler::output_image_description`]
    /// would answer is not the one it answered before.
    pub fn output_changed(&mut self, output: &Output) {
        self.outputs.prune();
        for watcher in self.outputs.iter().filter_map(|watcher| watcher.upgrade().ok()) {
            let watches_it = watcher
                .data::<OutputData>()
                .and_then(OutputData::output)
                .is_some_and(|watched| &watched == output);
            if watches_it {
                watcher.image_description_changed();
            }
        }
    }

    /// Tells the clients that ask for the preferred description of `surface` that it
    /// changed to `preferred`
    pub fn preferred_changed(&mut self, surface: &WlSurface, preferred: &ImageDescription) {
        self.feedbacks.prune();
        for watcher in self.feedbacks.iter().filter_map(|watcher| watcher.upgrade().ok()) {
            let watches_it = watcher
                .data::<FeedbackData>()
                .and_then(FeedbackData::surface)
                .is_some_and(|watched| &watched == surface);
            if watches_it {
                surface::send_preferred_changed(&watcher, preferred);
            }
        }
    }

    pub(crate) fn watch_output(&mut self, watcher: &WpColorManagementOutputV1) {
        self.outputs.push(watcher.downgrade());
    }

    pub(crate) fn watch_preferred(&mut self, watcher: &WpColorManagementSurfaceFeedbackV1) {
        self.feedbacks.push(watcher.downgrade());
    }

    /// How many output watchers are kept, the dead ones since the last prune included
    #[cfg(test)]
    pub(crate) fn output_watchers(&self) -> usize {
        self.outputs.len()
    }
}

/// What a compositor decides about color
pub trait ColorManagementHandler {
    /// The [`ColorManagementState`] of the compositor
    fn color_management_state(&mut self) -> &mut ColorManagementState;

    /// The description of an output: how it shows what it is given
    fn output_image_description(&mut self, output: &Output) -> ImageDescription;

    /// The description a client should prefer for the content of a surface
    ///
    /// It is usually the one of the output the surface is mostly on.
    fn preferred_image_description(&mut self, surface: &WlSurface) -> ImageDescription;
}

/// The description a client set on a surface, once its `wl_surface.commit` applied
pub(crate) type SurfaceDescription = Option<Arc<ImageDescription>>;

#[cfg(test)]
mod wire_tests;
