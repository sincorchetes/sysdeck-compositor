// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Creating a tool handle and its grabs

use super::*;

impl<D: TabletSeatHandler + 'static> TabletToolHandle<D> {
    pub(in crate::input::tablet) fn new<F>(descriptor: TabletToolDescriptor, default_grab: F) -> Self
    where
        F: Fn() -> Box<dyn TabletToolGrab<D>> + Send + 'static,
    {
        Self {
            arc: Arc::new(TabletToolRc {
                descriptor,
                inner: Mutex::new(TabletToolInternal::new(default_grab)),
                grab: Mutex::new(None),
                #[cfg(feature = "wayland_frontend")]
                wp_tablet_tool: Default::default(),
            }),
        }
    }

    /// Change the current grab on this tablet tool to the provided grab.
    ///
    /// If focus is set to [`Focus::Clear`], any currently focused client object will be unfocused.
    ///
    /// Overwrites any current grab.
    ///
    /// Calling this function prior to calling proximity_in will not set the grab.
    pub fn set_grab<G: TabletToolGrab<D> + 'static>(
        &self,
        data: &mut D,
        grab: G,
        time: InputTime,
        serial: Serial,
        focus: Focus,
    ) {
        let mut grab_lock = self.arc.grab.lock().unwrap();
        let mut inner = self.arc.inner.lock().unwrap();

        if let Some(mut grab) = grab_lock.take() {
            grab.handler.unset(data);
        }

        if !inner.in_proximity() {
            tracing::warn!("set_grab called with an out of proximity tool.");
            return;
        }

        *grab_lock = Some(Grab {
            serial,
            handler: Box::new(grab),
        });

        let seat = self.get_seat(data);
        inner.post_set_grab(data, &seat, &self.arc.descriptor, time, serial, focus);
    }

    /// Remove any current grab on this tablet tool, resetting it to the default behavior.
    pub fn unset_grab(&self, data: &mut D, serial: Serial, time: InputTime) {
        let mut grab_lock = self.arc.grab.lock().unwrap();

        if let Some(mut grab) = grab_lock.take() {
            grab.handler.unset(data);
        }

        let seat = self.get_seat(data);
        let mut inner = self.arc.inner.lock().unwrap();
        inner.post_unset_grab(data, &seat, &self.arc.descriptor, serial, time, true);
    }

    /// Check if this tablet tool is currently grabbed with this serial
    pub fn has_grab(&self, serial: Serial) -> bool {
        self.with_grab(|s, _| s == serial).unwrap_or(false)
    }

    /// Check if this tablet tool is currently being grabbed.
    pub fn is_grabbed(&self) -> bool {
        self.arc.grab.lock().unwrap().is_some()
    }

    /// Return the start data for the grab, if any.
    pub fn grab_start_data(&self) -> Option<GrabStartData<D>> {
        self.with_grab(|_, g| g.start_data().clone())
    }

    /// Call `f` with the active grab, if any.
    pub fn with_grab<T>(&self, f: impl FnOnce(Serial, &dyn TabletToolGrab<D>) -> T) -> Option<T> {
        let grab = self.arc.grab.lock().unwrap();
        grab.as_ref().map(|grab| f(grab.serial, &*grab.handler))
    }

    /// Run function on grab, with inner handle
    pub(super) fn run_grab_with_inner_handle<F>(&self, data: &mut D, descriptor: &TabletToolDescriptor, f: F)
    where
        F: FnOnce(&mut D, &mut TabletToolInnerHandle<'_, D>, &mut dyn TabletToolGrab<D>),
    {
        let mut grab = self.arc.grab.lock().unwrap();

        // If this grab is associated with a surface that is no longer alive, discard it
        if let Some(Grab { serial: _, handler }) = &mut *grab
            && let Some((focus, _)) = &handler.start_data().focus
            && !focus.alive()
        {
            handler.unset(data);
            *grab = None;
        }

        let mut default_grab;
        let handler = if let Some(Grab { serial: _, handler }) = &mut *grab {
            &mut **handler
        } else {
            default_grab = Some((self.arc.inner.lock().unwrap().default_grab)());
            &mut **default_grab.as_mut().unwrap()
        };

        let seat = self.get_seat(data);
        let mut inner_handle = TabletToolInnerHandle {
            inner: &self.arc.inner,
            grab_op: GrabOp::Keep,
            descriptor,
            seat: &seat,
        };

        f(data, &mut inner_handle, handler);

        inner_handle.grab_op.apply(&mut grab);
    }
}
