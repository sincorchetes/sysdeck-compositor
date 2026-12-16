// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The tool methods of the tablet handle and of the tablet seat

use super::*;

impl<D: TabletSeatHandler + 'static> TabletToolHandle<D> {
    pub(super) fn new_bound<F>(descriptor: TabletToolDescriptor, default_grab: F) -> Self
    where
        F: Fn() -> Box<dyn TabletToolGrab<D>> + Send + 'static,
    {
        Self {
            arc: Arc::new(TabletToolRc {
                descriptor,
                inner: Mutex::new(TabletToolInternal::new(default_grab)),
                grab: Mutex::new(None),
                wp_tablet_tool: WpTabletToolHandle {
                    bound: true,
                    last_proximity_in: Default::default(),
                    last_down: Default::default(),
                    known_instances: Default::default(),
                },
            }),
        }
    }

    /// Attempt to retrieve a [`TabletToolHandle`] from an existing resource
    pub fn from_resource(tool: &ZwpTabletToolV2) -> Option<Self> {
        tool.data::<TabletToolUserData<D>>()?.handle.upgrade()
    }

    /// Return the raw [`ZwpTabletToolV2`] instance for a particular [`Client`]
    pub fn client_tools<'a>(&'a self, client: &Client) -> impl Iterator<Item = ZwpTabletToolV2> + 'a {
        let guard = self.arc.wp_tablet_tool.known_instances.lock().unwrap();
        new_locked_obj_iter_from_vec(guard, client.id())
    }
}

impl<D: TabletSeatHandler + 'static> TabletSeat<D> {
    /// Add a new tool to a seat and exposes it to wayland clients.
    ///
    /// Tool are usually added on [TabletToolProximityEvent] event.
    ///
    /// Calling this method on a seat that already has the same tool will overwrite it, and will be
    /// seen by clients as if the tool was removed and a new one was added.
    ///
    /// [TabletToolProximityEvent]: crate::backend::input::InputEvent::TabletToolProximity
    pub fn add_wp_tool(
        &self,
        state: &mut D,
        dh: &DisplayHandle,
        tool_desc: &TabletToolDescriptor,
    ) -> TabletToolHandle<D>
    where
        D: Dispatch<ZwpTabletToolV2, TabletToolUserData<D>>,
        D: CompositorHandler,
        <D as TabletSeatHandler>::ToolFocus: WaylandFocus,
    {
        self.add_wp_tool_with_grab(state, dh, tool_desc, || Box::new(tool::grab::DefaultGrab))
    }

    /// Add a new tool to a seat and allows the use of a custom default [`TabletToolGrab`]
    ///
    /// The default ghrab is used in case no other grab is currently active. When using
    /// [`TabletSeat::add_wp_tool`], it will use [`tool::DefaultGrab`] which will install
    /// [`tool::DownGrab`] on a down event. [`tool::DownGrab`] makes sure all further event will use
    /// the same target until an up or physical proximity out event.
    ///
    /// See [`TabletSeat::add_wp_tool`] for more information.
    pub fn add_wp_tool_with_grab<F>(
        &self,
        state: &mut D,
        dh: &DisplayHandle,
        tool_desc: &TabletToolDescriptor,
        default_grab: F,
    ) -> TabletToolHandle<D>
    where
        D: Dispatch<ZwpTabletToolV2, TabletToolUserData<D>>,
        D: CompositorHandler,
        <D as TabletSeatHandler>::ToolFocus: WaylandFocus,
        F: Fn() -> Box<dyn TabletToolGrab<D>> + Send + 'static,
    {
        let inner = &mut self.arc.lock().unwrap();

        let tool = inner.add_tool(tool_desc, default_grab, TabletToolHandle::new_bound);
        let instances = &mut inner.instances;

        for seat in instances.iter() {
            let Ok(seat) = seat.upgrade() else {
                continue;
            };

            if let Ok(client) = dh.get_client(seat.id()) {
                tool.arc
                    .wp_tablet_tool
                    .new_instance(state, &client, dh, &seat, tool.clone(), tool_desc);
            }
        }

        tool
    }
}
