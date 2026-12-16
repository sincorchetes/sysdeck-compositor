// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The touch handle and its shared state

use super::*;

/// An handle to a touch handler
///
/// It can be cloned and all clones manipulate the same internal state.
///
/// This handle gives you access to an interface to send touch events to your
/// clients.
///
/// When sending events using this handle, they will be intercepted by a touch
/// grab if any is active. See the [`TouchGrab`] trait for details.
pub struct TouchHandle<D: SeatHandler> {
    pub(crate) arc: Arc<TouchRc<D>>,
}

pub(crate) struct TouchRc<D: SeatHandler> {
    pub(crate) inner: Mutex<TouchInternal<D>>,
    // NOTE: If both grab and internal mutex are held, grab should be acquired first.
    // And internal mutex should not be held over a callback.
    pub(super) grab: Mutex<Option<Grab<dyn TouchGrab<D>>>>,
    #[cfg(feature = "wayland_frontend")]
    pub(crate) known_instances: Mutex<Vec<Weak<wayland_server::protocol::wl_touch::WlTouch>>>,
    #[cfg(feature = "wayland_frontend")]
    pub(crate) last_down: Mutex<HashMap<TouchSlot, Serial>>,
    // Unlike last_down, this is kept after the touch point goes up.
    #[cfg(feature = "wayland_frontend")]
    pub(crate) latest_down: Mutex<Option<Serial>>,
    pub(crate) span: tracing::Span,
}

#[cfg(not(feature = "wayland_frontend"))]
impl<D: SeatHandler> fmt::Debug for TouchHandle<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TouchHandle")
            .field("inner", &self.arc.inner)
            .field("grab", &self.arc.grab)
            .finish()
    }
}

#[cfg(feature = "wayland_frontend")]
impl<D: SeatHandler> fmt::Debug for TouchHandle<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TouchHandle")
            .field("inner", &self.arc.inner)
            .field("grab", &self.arc.grab)
            .field("known_instances", &self.arc.known_instances)
            .field("last_down", &self.arc.last_down)
            .field("latest_down", &self.arc.latest_down)
            .finish()
    }
}

impl<D: SeatHandler> Clone for TouchHandle<D> {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            arc: self.arc.clone(),
        }
    }
}

impl<D: SeatHandler> std::hash::Hash for TouchHandle<D> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.arc).hash(state)
    }
}

impl<D: SeatHandler> std::cmp::PartialEq for TouchHandle<D> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.arc, &other.arc)
    }
}

impl<D: SeatHandler> std::cmp::Eq for TouchHandle<D> {}
