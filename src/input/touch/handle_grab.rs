// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Creating a touch handle and its grabs

use super::*;

impl<D: SeatHandler + 'static> TouchHandle<D> {
    pub(crate) fn new<F>(default_grab: F) -> TouchHandle<D>
    where
        F: Fn() -> Box<dyn TouchGrab<D>> + Send + 'static,
    {
        TouchHandle {
            arc: Arc::new(TouchRc {
                inner: Mutex::new(TouchInternal::new(default_grab)),
                grab: Mutex::new(None),
                #[cfg(feature = "wayland_frontend")]
                known_instances: Mutex::new(Vec::new()),
                #[cfg(feature = "wayland_frontend")]
                last_down: Mutex::new(HashMap::new()),
                #[cfg(feature = "wayland_frontend")]
                latest_down: Mutex::new(None),
                span: info_span!("input_touch"),
            }),
        }
    }

    /// Change the current grab on this touch to the provided grab
    ///
    /// Overwrites any current grab.
    #[instrument(level = "debug", parent = &self.arc.span, skip(self, data, grab))]
    pub fn set_grab<G: TouchGrab<D> + 'static>(&self, data: &mut D, grab: G, serial: Serial) {
        let mut grab_lock = self.arc.grab.lock().unwrap();
        if let Some(mut grab) = grab_lock.take() {
            grab.handler.unset(data);
        }
        *grab_lock = Some(Grab {
            serial,
            handler: Box::new(grab),
        });
    }

    /// Remove any current grab on this touch, resetting it to the default behavior
    #[instrument(level = "debug", parent = &self.arc.span, skip(self, data))]
    pub fn unset_grab(&self, data: &mut D) {
        if let Some(mut grab) = self.arc.grab.lock().unwrap().take() {
            grab.handler.unset(data);
        }
    }

    /// Check if this touch is currently grabbed with this serial
    pub fn has_grab(&self, serial: Serial) -> bool {
        self.with_grab(|s, _| s == serial).unwrap_or(false)
    }

    /// Access the [`Serial`] of the last `wl_touch.down` event sent to a client.
    ///
    /// Touch has no enter event, so this is the equivalent of
    /// [`PointerHandle::last_enter`](crate::input::pointer::PointerHandle::last_enter)
    /// for validating serials, for example of xdg-activation tokens. It isn't cleared when the touch
    /// point goes up, since clients usually act on a tap after it ended.
    #[cfg(feature = "wayland_frontend")]
    pub fn last_down(&self) -> Option<Serial> {
        *self.arc.latest_down.lock().unwrap()
    }

    /// Check if this touch is currently being grabbed
    pub fn is_grabbed(&self) -> bool {
        self.arc.grab.lock().unwrap().is_some()
    }

    /// Returns the start data for the grab, if any.
    pub fn grab_start_data(&self) -> Option<GrabStartData<D>> {
        self.with_grab(|_, g| g.start_data().clone())
    }

    /// Calls `f` with the active grab, if any.
    pub fn with_grab<T>(&self, f: impl FnOnce(Serial, &dyn TouchGrab<D>) -> T) -> Option<T> {
        let grab = self.arc.grab.lock().unwrap();
        grab.as_ref().map(|grab| f(grab.serial, &*grab.handler))
    }

    /// Run function on grab, with inner handle
    pub(super) fn run_grab_with_inner_handle<F>(&self, data: &mut D, f: F)
    where
        F: FnOnce(&mut D, &mut TouchInnerHandle<'_, D>, &mut dyn TouchGrab<D>),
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
        let mut inner_handle = TouchInnerHandle {
            inner: &self.arc.inner,
            grab_op: GrabOp::Keep,
            seat: &seat,
        };

        f(data, &mut inner_handle, handler);

        inner_handle.grab_op.apply(&mut grab);
    }
}
