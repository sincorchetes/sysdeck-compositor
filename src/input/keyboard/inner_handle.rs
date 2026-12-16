// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The handle that a grab gets of the keyboard

use super::*;

/// This inner handle is accessed from inside a keyboard grab logic, and directly
/// sends event to the client
pub struct KeyboardInnerHandle<'a, D: SeatHandler> {
    pub(super) inner: &'a Mutex<KbdInternal<D>>,
    pub(super) grab_op: GrabOp<dyn KeyboardGrab<D>>,
    pub(super) seat: &'a Seat<D>,
}

impl<D: SeatHandler> fmt::Debug for KeyboardInnerHandle<'_, D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyboardInnerHandle")
            .field("inner", &self.inner)
            .field("seat", &self.seat.arc.name)
            .finish()
    }
}

impl<D: SeatHandler + 'static> KeyboardInnerHandle<'_, D> {
    /// Change the current grab on this keyboard to the provided grab
    ///
    /// Overwrites any current grab.
    pub fn set_grab<G: KeyboardGrab<D> + 'static>(
        &mut self,
        handler: &mut dyn KeyboardGrab<D>,
        data: &mut D,
        serial: Serial,
        grab: G,
    ) {
        handler.unset(data);
        self.grab_op = GrabOp::Set(serial, Box::new(grab));
    }

    /// Remove any current grab on this keyboard, resetting it to the default behavior
    ///
    /// This will also restore the focus of the underlying keyboard if restore_focus
    /// is [`true`]
    pub fn unset_grab(
        &mut self,
        handler: &mut dyn KeyboardGrab<D>,
        data: &mut D,
        serial: Serial,
        restore_focus: bool,
    ) {
        handler.unset(data);
        self.grab_op = GrabOp::Unset;
        // restore the focus
        if restore_focus {
            let focus = self.inner.lock().unwrap().pending_focus.clone();
            self.set_focus(data, focus, serial);
        }
    }

    /// Access the current focus of this keyboard
    pub fn current_focus(&self) -> Option<<D as SeatHandler>::KeyboardFocus> {
        self.inner.lock().unwrap().focus.as_ref().map(|f| f.0.clone())
    }

    /// Access the keymap file currently used by this keyboard.
    #[cfg(feature = "wayland_frontend")]
    pub(crate) fn with_keymap_file<R>(&self, f: impl FnOnce(&KeymapFile) -> R) -> R {
        // Only the keyboard's internal state is locked by this handle, not its keymap file.
        let keyboard = self.seat.get_keyboard().unwrap();
        let keymap_file = keyboard.arc.keymap.lock().unwrap();
        f(&keymap_file)
    }

    /// Get the reference to the xkb state.
    ///
    /// This can be used with [`KeysymHandle::new`] to examine how a keycode is modified
    /// by this keyboard's state
    pub fn xkb(&self) -> Arc<Mutex<Xkb>> {
        self.inner.lock().unwrap().xkb.clone()
    }

    /// Get the current modifiers state
    pub fn modifier_state(&self) -> ModifiersState {
        self.inner.lock().unwrap().mods_state
    }

    /// Send the input to the focused keyboards
    pub fn input(
        &mut self,
        data: &mut D,
        keycode: Keycode,
        key_state: KeyState,
        modifiers: Option<ModifiersState>,
        serial: Serial,
        time: InputTime,
    ) {
        let mut inner = self.inner.lock().unwrap();
        let inner = &mut *inner;

        let (focus, _) = match inner.focus.as_mut() {
            Some(focus) => focus,
            None => return,
        };

        #[cfg(feature = "wayland_frontend")]
        if let Some(keyboard_handle) = self.seat.get_keyboard() {
            let keymap_file = keyboard_handle.arc.keymap.lock().unwrap();
            let mods = inner.mods_state;
            keyboard_handle.send_keymap(data, &Some(focus), &keymap_file, mods);
        }

        let key = KeysymHandle {
            xkb: &inner.xkb,
            keycode,
        };

        focus.key(self.seat, data, key, key_state, serial, time);
        if let Some(mods) = modifiers {
            focus.modifiers(self.seat, data, mods, serial);
        }

        match key_state {
            KeyState::Pressed => inner.delivered_pressed_keys.insert(keycode),
            KeyState::Released => inner.delivered_pressed_keys.remove(&keycode),
        };
    }

    /// Iterate over the currently pressed keys.
    pub fn with_pressed_keysyms<F, R>(&self, f: F) -> R
    where
        F: FnOnce(Vec<KeysymHandle<'_>>) -> R,
        R: 'static,
    {
        let inner = self.inner.lock().unwrap();

        let xkb = inner.xkb.clone();

        let handles = inner
            .pressed_keys
            .iter()
            .map(|code| KeysymHandle {
                keycode: *code,
                xkb: &xkb,
            })
            .collect();

        // Don't hold inner lock across callback
        drop(inner);

        f(handles)
    }

    /// Set the current focus of this keyboard
    ///
    /// If the new focus is different from the previous one, any previous focus
    /// will be sent a [`wl_keyboard::Event::Leave`](wayland_server::protocol::wl_keyboard::Event::Leave)
    /// event, and if the new focus is not `None`,
    /// a [`wl_keyboard::Event::Enter`](wayland_server::protocol::wl_keyboard::Event::Enter) event will be sent.
    pub fn set_focus(
        &mut self,
        data: &mut D,
        focus: Option<<D as SeatHandler>::KeyboardFocus>,
        serial: Serial,
    ) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(focus) = focus {
            let old_focus = inner.focus.replace((focus.clone(), serial));
            match (focus, old_focus) {
                (focus, Some((old_focus, _))) if focus == old_focus => {
                    trace!("Focus unchanged");
                }
                (focus, Some((old_focus, _))) => {
                    trace!("Focus set to new surface");
                    inner.delivered_pressed_keys = inner.forwarded_pressed_keys.clone();
                    let (keys, mods) = inner.focus_enter_state();

                    focus.replace(old_focus, self.seat, data, keys, mods, serial);
                    data.focus_changed(self.seat, Some(&focus));
                }
                (focus, None) => {
                    inner.delivered_pressed_keys = inner.forwarded_pressed_keys.clone();
                    let (keys, mods) = inner.focus_enter_state();

                    focus.enter(self.seat, data, keys, serial);
                    focus.modifiers(self.seat, data, mods, serial);
                    data.focus_changed(self.seat, Some(&focus));
                }
            }
        } else if let Some((old_focus, _)) = inner.focus.take() {
            trace!("Focus unset");
            inner.delivered_pressed_keys.clear();
            old_focus.leave(self.seat, data, serial);
        }
    }
}
