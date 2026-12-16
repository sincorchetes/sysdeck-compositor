// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The shared state of a tablet tool

use super::*;

pub(crate) struct TabletToolRc<D: TabletSeatHandler> {
    pub(crate) descriptor: TabletToolDescriptor,
    // We want to drop the wp_tablet_tool before the tablet stored in inner, so clients receive
    // tool's destroy events before tablet's destroy.
    #[cfg(feature = "wayland_frontend")]
    pub(crate) wp_tablet_tool: crate::wayland::tablet_manager::tablet_tool::WpTabletToolHandle,
    pub(crate) inner: Mutex<TabletToolInternal<D>>,
    // NOTE: If both grab and internal mutex are held, grab should be acquired first.
    // And internal mutex should not be held over a callback.
    pub(crate) grab: Mutex<Option<Grab<dyn TabletToolGrab<D>>>>,
}

#[cfg(not(feature = "wayland_frontend"))]
impl<D: TabletSeatHandler> fmt::Debug for TabletToolRc<D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabletToolRc")
            .field("descriptor", &self.descriptor)
            .field("inner", &self.inner)
            .field("grab", &self.grab)
            .finish()
    }
}

#[cfg(feature = "wayland_frontend")]
impl<D: TabletSeatHandler> fmt::Debug for TabletToolRc<D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabletToolRc")
            .field("descriptor", &self.descriptor)
            .field("wp_tablet_tool", &self.wp_tablet_tool)
            .field("inner", &self.inner)
            .field("grab", &self.grab)
            .finish()
    }
}
