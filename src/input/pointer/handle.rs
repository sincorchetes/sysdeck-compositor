// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The pointer handle and its shared state

use super::*;

/// An handle to a pointer handler
///
/// It can be cloned and all clones manipulate the same internal state.
///
/// This handle gives you access to an interface to send pointer events to your
/// clients.
///
/// When sending events using this handle, they will be intercepted by a pointer
/// grab if any is active. See the [`PointerGrab`] trait for details.
pub struct PointerHandle<D: SeatHandler> {
    pub(crate) arc: Arc<PointerRc<D>>,
}

pub(crate) struct PointerRc<D: SeatHandler> {
    pub(crate) inner: Mutex<PointerInternal<D>>,
    // NOTE: If both grab and internal mutex are held, grab should be acquired first.
    // And internal mutex should not be held over a callback.
    pub(super) grab: Mutex<Option<Grab<dyn PointerGrab<D>>>>,
    #[cfg(feature = "wayland_frontend")]
    pub(crate) wl_pointer: crate::wayland::seat::pointer::WlPointerHandle,
    #[cfg(feature = "wayland_frontend")]
    pub(crate) wp_pointer_gestures: crate::wayland::pointer_gestures::WpPointerGesturePointerHandle,
    #[cfg(feature = "wayland_frontend")]
    pub(crate) wp_relative: crate::wayland::relative_pointer::WpRelativePointerHandle,
    pub(crate) span: tracing::Span,
}

#[cfg(not(feature = "wayland_frontend"))]
impl<D: SeatHandler> fmt::Debug for PointerHandle<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PointerHandle")
            .field("inner", &self.arc.inner)
            .field("grab", &self.arc.grab)
            .finish()
    }
}

#[cfg(feature = "wayland_frontend")]
impl<D: SeatHandler> fmt::Debug for PointerHandle<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PointerHandle")
            .field("inner", &self.arc.inner)
            .field("grab", &self.arc.grab)
            .field("wl_seat", &self.arc.wl_pointer)
            .field("wp_pointer_gestures", &self.arc.wp_pointer_gestures)
            .field("wp_relative", &self.arc.wp_relative)
            .finish()
    }
}

impl<D: SeatHandler> Clone for PointerHandle<D> {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            arc: self.arc.clone(),
        }
    }
}

impl<D: SeatHandler> std::hash::Hash for PointerHandle<D> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.arc).hash(state)
    }
}

impl<D: SeatHandler> std::cmp::PartialEq for PointerHandle<D> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.arc, &other.arc)
    }
}

impl<D: SeatHandler> std::cmp::Eq for PointerHandle<D> {}
