// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Adding, getting and removing the tablets and tools of a seat

use super::*;

impl<D: TabletSeatHandler + 'static> TabletSeat<D> {
    /// Add a new tablet to a seat.
    ///
    /// You can either add tablet on [DeviceAdded] event, or you can add tablet based
    /// on tool event, then clients will not know about devices that are not being used.
    ///
    /// If the tablet was already known it removes it and recreate a new handle. Because
    /// [`TabletToolHandle`] will keep a handle to the [`Tablet`] while in proximity, it may appears
    /// to clients that the tablet hasn't been removed until the tool leave its proximity.
    ///
    /// [DeviceAdded]: crate::backend::input::InputEvent::DeviceAdded
    pub fn add_tablet(&self, tablet_desc: &TabletDescriptor) -> Tablet {
        self.arc.lock().unwrap().add_tablet(tablet_desc, Tablet::new)
    }

    /// Get a handler to a tablet
    pub fn get_tablet(&self, tablet_desc: &TabletDescriptor) -> Option<Tablet> {
        self.arc.lock().unwrap().tablets.get(tablet_desc).cloned()
    }

    /// Count all tablet devices
    pub fn count_tablets(&self) -> usize {
        self.arc.lock().unwrap().tablets.len()
    }

    /// Remove tablet device
    ///
    /// Called when tablet is no longer available, for example on [DeviceRemoved] event.
    ///
    /// [DeviceRemoved]: crate::backend::input::InputEvent::DeviceRemoved
    pub fn remove_tablet(&self, tablet_desc: &TabletDescriptor) {
        self.arc.lock().unwrap().tablets.remove(tablet_desc);
    }

    /// Remove all tablet devices
    pub fn clear_tablets(&self) {
        self.arc.lock().unwrap().tablets.clear();
    }

    /// Add a new tool to a seat.
    ///
    /// Tool are usually added on [TabletToolProximityEvent] event.
    ///
    /// Calling this method on a seat that already has the same tool will overwrite it, and will be
    /// seen by clients as if the tool was removed and a new one was added.
    ///
    /// [TabletToolProximityEvent]: crate::backend::input::InputEvent::TabletToolProximity
    pub fn add_tool(&self, tool_desc: &TabletToolDescriptor) -> TabletToolHandle<D> {
        self.add_tool_with_default_grab(tool_desc, || Box::new(tool::DefaultGrab))
    }

    /// Add a new tool to a seat and allows the use of a custom default [`TabletToolGrab`]
    ///
    /// The default ghrab is used in case no other grab is currently active. When using
    /// [`TabletSeat::add_tool`], it will use [`tool::DefaultGrab`] which will install
    /// [`tool::DownGrab`] on a down event. [`tool::DownGrab`] makes sure all further event will use
    /// the same target until an up or physical proximity out event.
    ///
    /// See [`TabletSeat::add_tool`] for more information.
    pub fn add_tool_with_default_grab<F>(
        &self,
        tool_desc: &TabletToolDescriptor,
        default_grab: F,
    ) -> TabletToolHandle<D>
    where
        F: Fn() -> Box<dyn TabletToolGrab<D>> + Send + 'static,
    {
        self.arc
            .lock()
            .unwrap()
            .add_tool(tool_desc, default_grab, TabletToolHandle::new)
    }

    /// Get a handle to a tablet tool.
    pub fn get_tool(&self, tool_desc: &TabletToolDescriptor) -> Option<TabletToolHandle<D>> {
        self.arc.lock().unwrap().tools.get(tool_desc).cloned()
    }

    /// Count all tablet tool devices
    pub fn count_tools(&self) -> usize {
        self.arc.lock().unwrap().tools.len()
    }

    /// Get a map of all tablet tools known by this [`TabletSeat`].
    pub fn get_tools(&self) -> HashMap<TabletToolDescriptor, TabletToolHandle<D>> {
        self.arc.lock().unwrap().tools.clone()
    }

    /// Remove tablet tool device
    ///
    /// Policy of tool removal is a compositor-specific.
    ///
    /// One possible policy would be to remove a tool when all tablets the tool was used on are removed.
    pub fn remove_tool(&self, tool_desc: &TabletToolDescriptor) {
        self.arc.lock().unwrap().tools.remove(tool_desc);
    }

    /// Remove all tablet tool devices
    pub fn clear_tools(&self) {
        self.arc.lock().unwrap().tools.clear();
    }
}
