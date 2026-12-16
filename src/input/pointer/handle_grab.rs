// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Creating a pointer handle and its grabs

use super::*;

impl<D: SeatHandler + 'static> PointerHandle<D> {
    pub(crate) fn new() -> PointerHandle<D> {
        PointerHandle {
            arc: Arc::new(PointerRc {
                inner: Mutex::new(PointerInternal::new()),
                grab: Mutex::new(None),
                #[cfg(feature = "wayland_frontend")]
                wl_pointer: crate::wayland::seat::pointer::WlPointerHandle::default(),
                #[cfg(feature = "wayland_frontend")]
                wp_pointer_gestures: crate::wayland::pointer_gestures::WpPointerGesturePointerHandle::default(
                ),
                #[cfg(feature = "wayland_frontend")]
                wp_relative: crate::wayland::relative_pointer::WpRelativePointerHandle::default(),
                span: info_span!("input_pointer"),
            }),
        }
    }

    /// Change the current grab on this pointer to the provided grab
    ///
    /// If focus is set to [`Focus::Clear`] any currently focused surface will be unfocused.
    ///
    /// Overwrites any current grab.
    #[instrument(level = "debug", parent = &self.arc.span, skip(self, data, grab))]
    pub fn set_grab<G: PointerGrab<D> + 'static>(&self, data: &mut D, grab: G, serial: Serial, focus: Focus) {
        let seat = self.get_seat(data);

        let mut grab_lock = self.arc.grab.lock().unwrap();
        if let Some(mut grab) = grab_lock.take() {
            grab.handler.unset(data);
        }
        *grab_lock = Some(Grab {
            serial,
            handler: Box::new(grab),
        });

        self.arc
            .inner
            .lock()
            .unwrap()
            .post_set_grab(data, &seat, serial, focus);
    }

    /// Remove any current grab on this pointer, resetting it to the default behavior
    #[instrument(level = "debug", parent = &self.arc.span, skip(self, data))]
    pub fn unset_grab(&self, data: &mut D, serial: Serial, time: InputTime) {
        let mut grab_lock = self.arc.grab.lock().unwrap();
        if let Some(mut grab) = grab_lock.take() {
            grab.handler.unset(data);
        }

        let seat = self.get_seat(data);
        self.arc
            .inner
            .lock()
            .unwrap()
            .post_unset_grab(data, &seat, serial, time, true);
    }

    /// Check if this pointer is currently grabbed with this serial
    pub fn has_grab(&self, serial: Serial) -> bool {
        self.with_grab(|s, _| s == serial).unwrap_or(false)
    }

    /// Check if this pointer is currently being grabbed
    pub fn is_grabbed(&self) -> bool {
        self.arc.grab.lock().unwrap().is_some()
    }

    /// Returns the start data for the grab, if any.
    pub fn grab_start_data(&self) -> Option<GrabStartData<D>> {
        self.with_grab(|_, g| g.start_data().clone())
    }

    /// Calls `f` with the active grab, if any.
    pub fn with_grab<T>(&self, f: impl FnOnce(Serial, &dyn PointerGrab<D>) -> T) -> Option<T> {
        let grab = self.arc.grab.lock().unwrap();
        grab.as_ref().map(|grab| f(grab.serial, &*grab.handler))
    }

    /// Run function on grab, with inner handle
    pub(super) fn run_grab_with_inner_handle<F>(&self, data: &mut D, f: F)
    where
        F: FnOnce(&mut D, &mut PointerInnerHandle<'_, D>, &mut dyn PointerGrab<D>),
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

        let handler = if let Some(Grab { serial: _, handler }) = &mut *grab {
            &mut **handler
        } else {
            &mut DefaultGrab
        };

        let seat = self.get_seat(data);
        let mut inner_handle = PointerInnerHandle {
            inner: &self.arc.inner,
            grab_op: GrabOp::Keep,
            seat: &seat,
        };

        f(data, &mut inner_handle, handler);

        inner_handle.grab_op.apply(&mut grab);
    }
}
