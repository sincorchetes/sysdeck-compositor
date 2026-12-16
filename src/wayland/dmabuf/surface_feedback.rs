// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The dmabuf feedback of a surface

use super::*;

#[derive(Debug)]
pub(super) struct SurfaceDmabufFeedbackStateInner {
    pub(super) feedback: DmabufFeedback,
    pub(super) known_instances:
        Vec<wayland_server::Weak<zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1>>,
}

/// Feedback state for a surface
#[derive(Debug, Clone)]
pub struct SurfaceDmabufFeedbackState {
    pub(super) inner: Arc<Mutex<SurfaceDmabufFeedbackStateInner>>,
}

impl SurfaceDmabufFeedbackState {
    /// Get the surface dmabuf feedback stored in the surface states
    ///
    /// Returns `None` if no feedback has been requested
    pub fn from_states(states: &compositor::SurfaceData) -> Option<&Self> {
        states.data_map.get::<SurfaceDmabufFeedbackState>()
    }

    /// Set the feedback for this surface
    ///
    /// Note: If the feedback equals the current feedback this function does nothing
    pub fn set_feedback(&self, feedback: &DmabufFeedback) {
        let mut guard = self.inner.lock().unwrap();
        if &guard.feedback == feedback {
            return;
        }

        for instance in guard.known_instances.iter().filter_map(|i| i.upgrade().ok()) {
            feedback.send(&instance);
        }

        guard.feedback = feedback.clone();
    }

    pub(super) fn add_instance(
        &self,
        instance: &zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1,
    ) -> DmabufFeedback {
        let mut guard = self.inner.lock().unwrap();
        guard.known_instances.push(instance.downgrade());
        guard.feedback.clone()
    }

    pub(super) fn remove_instance(&self, instance: &zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1) {
        self.inner
            .lock()
            .unwrap()
            .known_instances
            .retain(|i| i != instance);
    }
}
