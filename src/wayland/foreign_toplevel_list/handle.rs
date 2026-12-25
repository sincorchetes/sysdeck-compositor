// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The handler trait and the handles of a foreign toplevel

use super::*;

/// Handler for foreign toplevel list protocol
pub trait ForeignToplevelListHandler: 'static {
    /// [ForeignToplevelListState] getter
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState;
}

#[derive(Debug)]
pub(super) struct ForeignToplevelHandleInner {
    pub(super) identifier: String,
    pub(super) title: String,
    pub(super) app_id: String,
    // Each ExtForeignToplevelHandleV1 contains the handle in it's user data,
    // so this ref has to be weak
    pub(super) instances: Vec<Weak<ExtForeignToplevelHandleV1>>,
    pub(super) closed: bool,
}

impl ForeignToplevelHandleInner {
    /// The toplevel has been closed
    pub(super) fn send_closed(&mut self) {
        if self.closed {
            return;
        }

        self.closed = true;
        // drain to prevent any events from being sent to closed handles
        for toplevel in self.instances.drain(..) {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.closed();
            }
        }
    }
}

impl Drop for ForeignToplevelHandleInner {
    fn drop(&mut self) {
        self.send_closed()
    }
}

/// Weak version of [ForeignToplevelHandle]
#[derive(Debug, Clone)]
pub struct ForeignToplevelWeakHandle {
    pub(super) inner: std::sync::Weak<(Mutex<ForeignToplevelHandleInner>, UserDataMap)>,
}

impl ForeignToplevelWeakHandle {
    /// Upgrade weak [ForeignToplevelWeakHandle] to strong [ForeignToplevelHandle]
    pub fn upgrade(&self) -> Option<ForeignToplevelHandle> {
        Some(ForeignToplevelHandle {
            inner: self.inner.upgrade()?,
        })
    }
}

/// Handle of a toplevel, used to update title or app_id, after initial handle creation
///
/// eg.
/// ```no_run
/// use sysdeck_compositor::wayland::foreign_toplevel_list::ForeignToplevelHandle;
/// let handle: ForeignToplevelHandle = todo!();
///
/// // Handle can be used to update title and app_id
/// handle.send_title("abc");
/// handle.send_app_id("com.example");
/// handle.send_done();
///
/// // Handle can also be used to close the window, after this call the handle will become inert,
/// // and the handle will no longer be announced to clients
/// handle.send_closed();
/// ```
#[derive(Debug, Clone)]
pub struct ForeignToplevelHandle {
    pub(super) inner: Arc<(Mutex<ForeignToplevelHandleInner>, UserDataMap)>,
}

impl ForeignToplevelHandle {
    pub(super) fn new(
        title: String,
        app_id: String,
        identifier: String,
        instances: Vec<Weak<ExtForeignToplevelHandleV1>>,
    ) -> Self {
        Self {
            inner: Arc::new((
                Mutex::new(ForeignToplevelHandleInner {
                    identifier,
                    title,
                    app_id,
                    instances,
                    closed: false,
                }),
                UserDataMap::new(),
            )),
        }
    }

    /// Downgrade strong [ForeignToplevelHandle] to weak [ForeignToplevelWeakHandle]
    pub fn downgrade(&self) -> ForeignToplevelWeakHandle {
        ForeignToplevelWeakHandle {
            inner: Arc::downgrade(&self.inner),
        }
    }

    /// Attempt to retrieve [ForeignToplevelHandle] from an existing resource
    pub fn from_resource(resource: &ExtForeignToplevelHandleV1) -> Option<Self> {
        resource.data::<Self>().cloned()
    }

    /// Retrieve [`ExtForeignToplevelHandleV1`]
    /// instances for this handle.
    pub fn resources(&self) -> Vec<ExtForeignToplevelHandleV1> {
        let inner = self.inner.0.lock().unwrap();
        inner
            .instances
            .iter()
            .filter_map(|weak| weak.upgrade().ok())
            .collect()
    }

    /// Retrieve [`ExtForeignToplevelHandleV1`]
    /// instances for this handle of a given [`Client`].
    pub fn resources_for_client(&self, client: &Client) -> Vec<ExtForeignToplevelHandleV1> {
        self.resources()
            .into_iter()
            .filter(|handle| handle.client().as_ref().is_some_and(|c| c == client))
            .collect()
    }

    /// Access the [UserDataMap] associated with this [ForeignToplevelHandle]
    pub fn user_data(&self) -> &UserDataMap {
        &self.inner.1
    }

    /// The title of the toplevel has changed.
    ///
    /// [Self::send_done] has to be called to finalize the update
    pub fn send_title(&self, title: &str) {
        let mut inner = self.inner.0.lock().unwrap();
        if inner.title == title {
            return;
        }

        inner.title = title.to_string();

        for toplevel in inner.instances.iter() {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.title(title.to_string());
            }
        }
    }

    /// The app_id of the toplevel has changed.
    ///
    /// [Self::send_done] has to be called to finalize the update
    pub fn send_app_id(&self, app_id: &str) {
        let mut inner = self.inner.0.lock().unwrap();
        if inner.app_id == app_id {
            return;
        }

        inner.app_id = app_id.to_string();

        for toplevel in inner.instances.iter() {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.app_id(app_id.to_string());
            }
        }
    }

    /// This event is should be sent after all changes in the toplevel state have been sent.
    pub fn send_done(&self) {
        let inner = self.inner.0.lock().unwrap();
        for toplevel in inner.instances.iter() {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.done();
            }
        }
    }

    /// The toplevel has been closed
    pub fn send_closed(&self) {
        self.inner.0.lock().unwrap().send_closed();
    }

    /// A stable identifier for a toplevel
    pub fn identifier(&self) -> String {
        self.inner.0.lock().unwrap().identifier.clone()
    }

    /// The title of the toplevel
    pub fn title(&self) -> String {
        self.inner.0.lock().unwrap().title.clone()
    }

    /// The app id of the toplevel
    pub fn app_id(&self) -> String {
        self.inner.0.lock().unwrap().app_id.clone()
    }

    /// The toplevel has been closed
    pub fn is_closed(&self) -> bool {
        self.inner.0.lock().unwrap().closed
    }

    /// Check if two toplevel handles belong to the same toplevel.
    pub fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
            || self.inner.0.lock().unwrap().identifier == other.inner.0.lock().unwrap().identifier
    }

    pub(super) fn init_new_instance(&self, toplevel: ExtForeignToplevelHandleV1) {
        debug_assert!(
            !self.is_closed(),
            "No handles should ever be created for closed toplevel"
        );

        toplevel.identifier(self.identifier());
        toplevel.title(self.title());
        toplevel.app_id(self.app_id());
        toplevel.done();

        self.inner.0.lock().unwrap().instances.push(toplevel.downgrade());
    }

    pub(super) fn remove_instance(&self, instance: &ExtForeignToplevelHandleV1) {
        let mut inner = self.inner.0.lock().unwrap();
        if let Some(pos) = inner.instances.iter().position(|i| i == instance) {
            inner.instances.remove(pos);
        }
    }
}
