// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The grab methods of a keyboard handle

use super::*;

impl<D: SeatHandler + 'static> KeyboardHandle<D> {
    /// Change the current grab on this keyboard to the provided grab
    ///
    /// Overwrites any current grab.
    pub fn set_grab<G: KeyboardGrab<D> + 'static>(&self, data: &mut D, grab: G, serial: Serial) {
        let mut grab_lock = self.arc.grab.lock().unwrap();
        if let Some(mut grab) = grab_lock.take() {
            grab.handler.unset(data);
        }
        *grab_lock = Some(Grab {
            serial,
            handler: Box::new(grab),
        });
    }

    /// Remove any current grab on this keyboard, resetting it to the default behavior
    pub fn unset_grab(&self, data: &mut D) {
        if let Some(mut grab) = self.arc.grab.lock().unwrap().take() {
            grab.handler.unset(data);
        }
    }

    /// Check if this keyboard is currently grabbed with this serial
    pub fn has_grab(&self, serial: Serial) -> bool {
        self.with_grab(|s, _| s == serial).unwrap_or(false)
    }

    /// Check if this keyboard is currently being grabbed
    pub fn is_grabbed(&self) -> bool {
        self.arc.grab.lock().unwrap().is_some()
    }

    /// Returns the start data for the grab, if any.
    pub fn grab_start_data(&self) -> Option<GrabStartData<D>> {
        self.with_grab(|_, g| g.start_data().clone())
    }

    /// Calls `f` with the active grab, if any.
    pub fn with_grab<T>(&self, f: impl FnOnce(Serial, &dyn KeyboardGrab<D>) -> T) -> Option<T> {
        let grab = self.arc.grab.lock().unwrap();
        grab.as_ref().map(|grab| f(grab.serial, &*grab.handler))
    }

    /// Run function on grab, with inner handle
    pub(super) fn run_grab_with_inner_handle<F>(&self, data: &mut D, f: F)
    where
        F: FnOnce(&mut D, &mut KeyboardInnerHandle<'_, D>, &mut dyn KeyboardGrab<D>),
    {
        let mut grab = self.arc.grab.lock().unwrap();

        // If this grab is associated with a surface that is no longer alive, discard it
        if let Some(Grab { serial: _, handler }) = &mut *grab
            && let Some(focus) = &handler.start_data().focus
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
        let mut inner_handle = KeyboardInnerHandle {
            inner: &self.arc.internal,
            grab_op: GrabOp::Keep,
            seat: &seat,
        };

        f(data, &mut inner_handle, handler);

        inner_handle.grab_op.apply(&mut grab);
    }
}
