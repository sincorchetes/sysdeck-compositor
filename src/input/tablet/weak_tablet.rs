// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The weak handle of a tablet and its extra methods

use super::*;

/// Weak variant of a [`Tablet`]
///
/// Does not keep associated data alive, and can be used to refer to a potentially already destroyed
/// tablet.
#[derive(Debug)]
pub struct WeakTablet(pub(super) Weak<TabletRc>);

impl Clone for WeakTablet {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl WeakTablet {
    /// Try to retrieve the original `Tablet` if it still exists
    pub fn upgrade(&self) -> Option<Tablet> {
        self.0.upgrade().map(|arc| Tablet { arc })
    }

    /// Check if this tablet is still alive
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() != 0
    }
}

impl Tablet {
    /// Create a weak reference to this tablet
    pub fn downgrade(&self) -> WeakTablet {
        WeakTablet(Arc::downgrade(&self.arc))
    }
}
