// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Cached state of the presentation feedbacks of a surface.

use super::*;

/// State of a single presentation feedback requested
/// for a surface
#[derive(Debug, Default)]
pub struct PresentationFeedbackCachedState {
    /// Holds the registered presentation feedbacks
    pub callbacks: Vec<PresentationFeedbackCallback>,
}

/// How many feedbacks a surface keeps before the commit. A client asks for one for each frame it
/// wants to know about; past it the oldest are told they were discarded and let go, or their
/// objects would stay for as long as the client lives. The oldest and not the new one, because
/// `discarded` ends the object, and a new object cannot be ended while the request that made it
/// is still being handled.
pub(super) const MAX_PENDING_FEEDBACKS: usize = 1024;

impl PresentationFeedbackCachedState {
    pub(super) fn add_callback(
        &mut self,
        surface: &wl_surface::WlSurface,
        clk_id: u32,
        callback: wp_presentation_feedback::WpPresentationFeedback,
    ) {
        if self.callbacks.len() >= MAX_PENDING_FEEDBACKS {
            self.callbacks.remove(0).discarded();
        }
        self.callbacks.push(PresentationFeedbackCallback {
            surface: surface.downgrade(),
            clk_id,
            callback,
        });
    }
}

impl Cacheable for PresentationFeedbackCachedState {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        PresentationFeedbackCachedState {
            callbacks: std::mem::take(&mut self.callbacks),
        }
    }

    fn merge_into(mut self, into: &mut Self, _dh: &DisplayHandle) {
        // In case our cached state does not contain any callbacks we can
        // exit early. This is important for commits on a subsurface tree
        // where we might end up merging the state multiple times which
        // would override the callbacks without this check.
        if self.callbacks.is_empty() {
            return;
        }

        // discard unprocessed callbacks as defined by the spec
        // ...the user did not see the content update because it was superseded...
        for callback in std::mem::replace(&mut into.callbacks, std::mem::take(&mut self.callbacks)) {
            callback.discarded();
        }
    }
}

impl Drop for PresentationFeedbackCachedState {
    fn drop(&mut self) {
        // discard unprocessed callbacks as defined by the spec
        // ...the user did not see the content update because it was superseded or its surface destroyed...
        for callback in self.callbacks.drain(..) {
            callback.discarded();
        }
    }
}
