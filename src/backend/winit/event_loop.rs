// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The winit event loop and the state of its gestures

use super::*;

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub(super) struct WinitEventLoopInner {
    pub(super) window_attributes: WindowAttributes,
    pub(super) window: Option<Arc<dyn WinitWindow>>,
    pub(super) window_create_error: Option<Error>,
    pub(super) key_counter: u32,
    pub(super) scale_factor: f64,
    pub(super) pinch_gesture_state: PinchGestureState,
}

#[derive(Debug)]
pub(super) struct PinchGestureState {
    pub(super) scale: f64,
    pub(super) rotation: f64,
    pub(super) pan: LogicalPosition<f64>,
}

impl Default for PinchGestureState {
    fn default() -> Self {
        Self {
            scale: 1.0,
            rotation: 0.0,
            pan: (0., 0.).into(),
        }
    }
}

impl PinchGestureState {
    pub(super) fn reset(&mut self) {
        self.scale = 1.0;
        self.take_pending();
    }

    pub(super) fn push_rotation(&mut self, delta_ccw_deg: f64) {
        self.rotation -= delta_ccw_deg;
    }

    pub(super) fn push_pan(&mut self, delta_pan: LogicalPosition<f64>) {
        self.pan.x += delta_pan.x;
        self.pan.y += delta_pan.y;
    }

    pub(super) fn push_scale(&mut self, delta: f64) {
        if delta.is_finite() {
            self.scale += delta;
        }
    }

    pub(super) fn take_pending(&mut self) -> (f64, LogicalPosition<f64>) {
        let rotation = mem::take(&mut self.rotation);
        let pan = mem::take(&mut self.pan);

        (rotation, pan)
    }
}
/// Abstracted event loop of a [`WinitWindow`].
///
/// You can register it into `calloop` or call
/// [`dispatch_new_events`](WinitEventLoop::dispatch_new_events) periodically to receive any
/// events.
#[derive(Debug)]
pub struct WinitEventLoop {
    pub(super) inner: WinitEventLoopInner,
    pub(super) fake_token: Option<Token>,
    pub(super) initial_events: Vec<WinitEvent>,
    pub(super) pending_events: Vec<WinitEvent>,
    pub(super) event_loop: Generic<EventLoopAsFd>,
    pub(super) span: tracing::Span,
}

impl WinitEventLoop {
    /// Processes new events of the underlying event loop and calls the provided callback.
    ///
    /// You need to periodically call this function to keep the underlying event loop and
    /// [`WinitWindow`] active. Otherwise the window may not respond to user interaction.
    ///
    /// Returns an error if the [`WinitWindow`] the window has been closed. Calling
    /// `dispatch_new_events` again after the [`WinitWindow`] has been closed is considered an
    /// application error and unspecified behaviour may occur.
    ///
    /// The linked [`WinitGraphicsBackend`] will error with a lost context and should
    /// not be used anymore as well.
    #[instrument(level = "trace", parent = &self.span, skip_all)]
    #[profiling::function]
    pub fn dispatch_new_events<F>(&mut self, mut callback: F) -> PumpStatus
    where
        F: FnMut(WinitEvent),
    {
        // On first call, handle events produced during window creation
        for event in std::mem::take(&mut self.initial_events) {
            callback(event);
        }

        // SAFETY: we don't drop event loop ourselves.
        let event_loop = unsafe { self.event_loop.get_mut() };

        let Some(pump) = event_loop.0.pump_events_ext() else {
            return PumpStatus::Exit(1);
        };
        pump.pump_app_events(
            Some(Duration::ZERO),
            &mut WinitEventLoopApp {
                inner: &mut self.inner,
                callback,
            },
        )
    }
}
