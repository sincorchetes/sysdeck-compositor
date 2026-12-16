// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The handle of a tablet tool

use super::*;

/// Handle to a tablet tool
///
/// It can be cloned and all clones manipulate the same internal state.
///
/// This handle gives you access to an interface to sent tablet tool events to your clients. When
/// sending events using this handle, they will be intercepted by a tablet tool grab if any is
/// active. See [`TabletToolGrab`] trait for details.
///
/// As a tablet tool must be in proximity to a tablet, most methods on this object expect a prior
/// call to [`TabletToolHandle::proximity_in`].
pub struct TabletToolHandle<D: TabletSeatHandler> {
    pub(crate) arc: Arc<TabletToolRc<D>>,
}

impl<D: TabletSeatHandler> fmt::Debug for TabletToolHandle<D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabletToolHandle")
            .field("arc", &self.arc)
            .finish()
    }
}

impl<D: TabletSeatHandler> Clone for TabletToolHandle<D> {
    fn clone(&self) -> Self {
        Self {
            arc: self.arc.clone(),
        }
    }
}

impl<D: TabletSeatHandler> PartialEq for TabletToolHandle<D> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.arc, &other.arc)
    }
}

impl<D: TabletSeatHandler> Eq for TabletToolHandle<D> {}

impl<D: TabletSeatHandler> Hash for TabletToolHandle<D> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.arc).hash(state);
    }
}

/// Weak variant of a [`TabletToolHandle`]
///
/// Does not keep associated data alive, and can be used to refer to a potentially already destroyed
/// tablet tool.
#[derive(Debug)]
pub struct WeakTabletToolHandle<D: TabletSeatHandler>(pub(super) Weak<TabletToolRc<D>>);

impl<D: TabletSeatHandler> Clone for WeakTabletToolHandle<D> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<D: TabletSeatHandler> WeakTabletToolHandle<D> {
    /// Try to retrieve the original `TabletToolHandle` if it still exists
    pub fn upgrade(&self) -> Option<TabletToolHandle<D>> {
        self.0.upgrade().map(|arc| TabletToolHandle { arc })
    }

    /// Check if this tablet tool is still alive
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() != 0
    }
}

impl<D: TabletSeatHandler> TabletToolHandle<D> {
    /// Create a weak reference to this tablet tool
    pub fn downgrade(&self) -> WeakTabletToolHandle<D> {
        WeakTabletToolHandle(Arc::downgrade(&self.arc))
    }
}
