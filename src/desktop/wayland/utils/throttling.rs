// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The frame throttling state of a surface

use super::*;

/// Whether the renderer state shows no buffer to draw. Surfaces without renderer state are
/// not considered unmapped, so compositors managing buffers themselves keep receiving callbacks.
pub(super) fn surface_is_unmapped(states: &SurfaceData) -> bool {
    states
        .data_map
        .get::<RendererSurfaceStateUserData>()
        .is_some_and(|d| d.lock().unwrap().surface_view.is_none())
}

#[derive(Debug, Default)]
pub(super) struct SurfaceFrameThrottlingState(pub(super) Mutex<Option<Duration>>);

impl SurfaceFrameThrottlingState {
    pub fn is_overdue(&self, time: Duration, throttle: Option<Duration>) -> bool {
        if let Some(throttle) = throttle {
            let guard = self.0.lock().unwrap();
            guard
                .map(|last| time.saturating_sub(last) > throttle)
                .unwrap_or(true)
        } else {
            false
        }
    }

    pub fn update_last_sent(&self, time: Duration) {
        *self.0.lock().unwrap() = Some(time);
    }
}
