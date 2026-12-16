// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The state of the foreign toplevel list

use super::*;

/// State of the [ExtForeignToplevelListV1] global
#[derive(Debug)]
pub struct ForeignToplevelListState {
    pub(super) global: GlobalId,
    pub(super) toplevels: Vec<ForeignToplevelWeakHandle>,
    pub(super) list_instances: Vec<ExtForeignToplevelListV1>,
    pub(super) dh: DisplayHandle,
}

impl ForeignToplevelListState {
    /// Register new [ExtForeignToplevelListV1] global
    pub fn new<D>(dh: &DisplayHandle) -> Self
    where
        D: ForeignToplevelListHandler
            + GlobalDispatch<ExtForeignToplevelListV1, ForeignToplevelListGlobalData>,
    {
        Self::new_with_filter::<D>(dh, |_| true)
    }

    /// Register new [ExtForeignToplevelListV1] global with filter
    pub fn new_with_filter<D>(
        dh: &DisplayHandle,
        can_view: impl Fn(&Client) -> bool + Send + Sync + 'static,
    ) -> Self
    where
        D: ForeignToplevelListHandler
            + GlobalDispatch<ExtForeignToplevelListV1, ForeignToplevelListGlobalData>,
    {
        let global = dh.create_global::<D, ExtForeignToplevelListV1, _>(
            1,
            ForeignToplevelListGlobalData {
                filter: Box::new(can_view),
            },
        );

        Self {
            global,
            toplevels: Vec::new(),
            list_instances: Vec::new(),
            dh: dh.clone(),
        }
    }

    /// [ExtForeignToplevelListV1] GlobalId getter
    pub fn global(&self) -> GlobalId {
        self.global.clone()
    }

    /// This event is emitted whenever a new toplevel window is created.
    /// It is emitted for all toplevels, regardless of the app that has created them.
    pub fn new_toplevel<D>(
        &mut self,
        title: impl Into<String>,
        app_id: impl Into<String>,
    ) -> ForeignToplevelHandle
    where
        D: ForeignToplevelListHandler + Dispatch<ExtForeignToplevelHandleV1, ForeignToplevelHandle>,
    {
        self.new_toplevel_with_identifier::<D>(
            title,
            app_id,
            Alphanumeric.sample_string(&mut rand::rng(), 32),
        )
    }

    /// Create a new [`ForeignToplevelHandle`] using an arbitrary identifier.
    ///
    /// This function is similar to [`new_toplevel`], but lets the compositor specify the toplevel
    /// identifier. The identifier should be a non-empty string composed of up to 32 printable ascii
    /// characters.
    ///
    /// [`new_toplevel`]: ForeignToplevelListState::new_toplevel
    pub fn new_toplevel_with_identifier<D>(
        &mut self,
        title: impl Into<String>,
        app_id: impl Into<String>,
        identifier: impl Into<String>,
    ) -> ForeignToplevelHandle
    where
        D: ForeignToplevelListHandler + Dispatch<ExtForeignToplevelHandleV1, ForeignToplevelHandle>,
    {
        let identifier = identifier.into();
        assert!(
            !identifier.is_empty() && identifier.len() <= 32 && identifier.is_ascii(),
            "{} is not a valid identifier",
            identifier
        );

        let handle = ForeignToplevelHandle::new(
            title.into(),
            app_id.into(),
            identifier,
            Vec::with_capacity(self.list_instances.len()),
        );

        for instance in &self.list_instances {
            let Ok(client) = self.dh.get_client(instance.id()) else {
                continue;
            };

            let Ok(toplevel) = client.create_resource::<ExtForeignToplevelHandleV1, _, D>(
                &self.dh,
                instance.version(),
                handle.clone(),
            ) else {
                continue;
            };

            instance.toplevel(&toplevel);
            handle.init_new_instance(toplevel);
        }

        self.toplevels.push(handle.downgrade());

        handle
    }

    /// Remove the toplevel, and send closed event if needed
    ///
    /// Alternatively, you can just call [ForeignToplevelHandle::send_closed] and the handle will be
    /// lazely cleaned up, either by [Self::cleanup_closed_handles], or during next global bind
    pub fn remove_toplevel(&mut self, handle: &ForeignToplevelHandle) {
        handle.send_closed();

        // Compare on the unfiltered list: the index of a filtered iterator would point at a
        // different entry if a handle in front of this one was already dropped.
        self.toplevels
            .retain(|h| h.upgrade().is_some_and(|h| !Arc::ptr_eq(&h.inner, &handle.inner)));
    }

    /// Auto cleanup closed handles
    ///
    /// This is not needed if you already manually remove each handle with [Self::remove_toplevel]
    pub fn cleanup_closed_handles(&mut self) {
        self.toplevels.retain(|handle| {
            let Some(handle) = handle.upgrade() else {
                return false;
            };
            !handle.is_closed()
        });
    }
}
