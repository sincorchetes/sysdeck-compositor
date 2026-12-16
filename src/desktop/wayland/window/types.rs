// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The window types and their basic trait impls.

use super::*;

/// Represents the surface of a [`Window`]
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum WindowSurface {
    /// An xdg toplevel surface
    Wayland(ToplevelSurface),
}

#[derive(Debug)]
pub(crate) struct WindowInner {
    pub(crate) id: usize,
    pub(super) surface: WindowSurface,
    pub(super) bbox: Mutex<Rectangle<i32, Logical>>,
    pub(crate) z_index: AtomicU8,
    pub(super) user_data: UserDataMap,
}

impl Drop for WindowInner {
    fn drop(&mut self) {
        window_id::remove(self.id);
    }
}

/// Represents possible errors returned from a window ping
#[derive(Debug, thiserror::Error)]
#[cfg(feature = "wayland_frontend")]
pub enum PingError {
    /// This window's underlying surface does not support a ping protocol
    #[error("Ping not supported for this window")]
    NotSupported,
    /// The operation failed because the underlying surface has been destroyed
    #[error("The ping failed because the underlying surface has been destroyed")]
    DeadSurface,
    /// The provided serial cannot be used for a ping
    #[error("Invalid serial for ping")]
    InvalidSerial,
    /// There is already a ping pending
    #[error("There is already a ping pending `{0:?}`")]
    PingAlreadyPending(Serial),
}

#[cfg(feature = "wayland_frontend")]
impl From<crate::wayland::shell::PingError> for PingError {
    fn from(value: crate::wayland::shell::PingError) -> Self {
        use crate::wayland::shell::PingError;

        match value {
            PingError::DeadSurface => Self::DeadSurface,
            PingError::PingAlreadyPending(serial) => Self::PingAlreadyPending(serial),
        }
    }
}

/// Represents a single application window
#[derive(Debug, Clone)]
pub struct Window(pub(crate) Arc<WindowInner>);

impl PartialEq for Window {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl Eq for Window {}

impl Hash for Window {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.id.hash(state);
    }
}

impl IsAlive for Window {
    #[inline]
    fn alive(&self) -> bool {
        match &self.0.surface {
            WindowSurface::Wayland(s) => s.alive(),
        }
    }
}

impl Window {
    /// Create a weak reference to this window that does not prevent
    /// the inner resources from being dropped.
    pub fn downgrade(&self) -> WeakWindow {
        WeakWindow(Arc::downgrade(&self.0))
    }
}

impl WaylandFocus for Window {
    #[inline]
    fn wl_surface(&self) -> Option<Cow<'_, wl_surface::WlSurface>> {
        match &self.0.surface {
            WindowSurface::Wayland(s) => Some(Cow::Borrowed(s.wl_surface())),
        }
    }
}
