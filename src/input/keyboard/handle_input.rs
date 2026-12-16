// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Input and forwarding of key events

use super::*;

impl<D: SeatHandler + 'static> KeyboardHandle<D> {
    /// Handle a keystroke
    ///
    /// All keystrokes from the input backend should be fed _in order_ to this method of the
    /// keyboard handler. It will internally track the state of the keymap.
    ///
    /// The `filter` argument is expected to be a closure which will peek at the generated input
    /// as interpreted by the keymap before it is forwarded to the focused client. If this closure
    /// returns [`FilterResult::Forward`], the input will be sent to the client. If it returns
    /// [`FilterResult::Intercept`], a value can be passed to be returned by the whole function.
    /// This mechanism can be used to implement compositor-level key bindings for example.
    ///
    /// The module [`keysyms`] exposes definitions of all possible keysyms to be compared against.
    /// This includes non-character keysyms, such as XF86 special keys.
    #[instrument(level = "trace", parent = &self.arc.span, skip(self, data, filter))]
    pub fn input<T, F>(
        &self,
        data: &mut D,
        keycode: Keycode,
        state: KeyState,
        serial: Serial,
        time: InputTime,
        filter: F,
    ) -> Option<T>
    where
        F: FnOnce(&mut D, &ModifiersState, KeysymHandle<'_>) -> FilterResult<T>,
    {
        self.input_from_source(KeyboardSource::MAIN, data, keycode, state, serial, time, filter)
    }

    /// Like [`KeyboardHandle::input`], but attributes the event to a specific [`KeyboardSource`].
    #[allow(clippy::too_many_arguments)]
    pub fn input_from_source<T, F>(
        &self,
        source: KeyboardSource,
        data: &mut D,
        keycode: Keycode,
        state: KeyState,
        serial: Serial,
        time: InputTime,
        filter: F,
    ) -> Option<T>
    where
        F: FnOnce(&mut D, &ModifiersState, KeysymHandle<'_>) -> FilterResult<T>,
    {
        let (filter_result, mods_changed) = self.input_intercept(source, data, keycode, state, filter)?;
        if let FilterResult::Intercept(val) = filter_result {
            trace!("Input was intercepted by filter");
            return Some(val);
        }

        self.input_forward(data, keycode, state, serial, time, mods_changed);
        None
    }

    /// Release every key currently held by `source` (e.g. when a virtual keyboard is destroyed
    /// or a libei connection drops), forwarding the resulting releases to the focused client.
    ///
    /// This is a teardown-only path: the releases are forwarded directly and do not run
    /// the compositor's input filter, so a departing source can't trigger a key binding
    pub fn release_source(&self, data: &mut D, source: KeyboardSource) {
        let (transitioned, mods) = {
            let mut guard = self.arc.internal.lock().unwrap();
            let transitioned = guard.release_source_keys(source);
            (transitioned, guard.mods_state)
        };
        let _ = mods;
        let serial = SERIAL_COUNTER.next_serial();
        let time = InputTime::now();
        for keycode in transitioned {
            // modifiers may have changed as a modifier key was released; let input_forward
            // re-derive and send the current state.
            self.input_forward(data, keycode, KeyState::Released, serial, time, true);
        }
    }

    /// Update the state of the keyboard without forwarding the event to the focused client
    ///
    /// Useful in conjunction with [`KeyboardHandle::input_forward`] in case you want
    /// to asynchronously decide if the event should be forwarded to the focused client.
    ///
    /// Prefer using [`KeyboardHandle::input`] or [`KeyboardHandle::input_from_source`] if this
    /// decision can be done synchronously in the `filter` closure.
    ///
    /// `None` return means that the input was absorbed because it was already held/released
    /// beforehand, and must not be passed to [`KeyboardHandle::input_forward`].
    pub fn input_intercept<T, F>(
        &self,
        source: KeyboardSource,
        data: &mut D,
        keycode: Keycode,
        state: KeyState,
        filter: F,
    ) -> Option<(T, bool)>
    where
        F: FnOnce(&mut D, &ModifiersState, KeysymHandle<'_>) -> T,
    {
        trace!("Handling keystroke");

        let mut guard = self.arc.internal.lock().unwrap();
        let (mods_changed, leds_changed, is_transition) = guard.key_input(source, keycode, state);
        let led_state = guard.led_state;
        let mods_state = guard.mods_state;
        let xkb = guard.xkb.clone();
        std::mem::drop(guard);

        if leds_changed {
            let seat = self.get_seat(data);
            data.led_state_changed(&seat, led_state);
        }

        // The event was absorbed because another source is holding this keycode: don't
        // double-run the filter (avoids re-triggering shortcuts) and don't forward a duplicate.
        if !is_transition {
            // If is_transition is false, the key hasn't hit xkb, so mods_changed cannot be true.
            debug_assert!(
                !mods_changed,
                "mods cannot change for a key already held/released"
            );
            return None;
        }

        let key_handle = KeysymHandle { xkb: &xkb, keycode };
        trace!(mods_state = ?mods_state, sym = xkb::keysym_get_name(key_handle.modified_sym()), "Calling input filter");
        let filter_result = filter(data, &mods_state, key_handle);

        Some((filter_result, mods_changed))
    }

    /// Forward a key event to the focused client
    ///
    /// Useful in conjunction with [`KeyboardHandle::input_intercept`].
    pub fn input_forward(
        &self,
        data: &mut D,
        keycode: Keycode,
        state: KeyState,
        serial: Serial,
        time: InputTime,
        mods_changed: bool,
    ) {
        self.forward(data, keycode, state, serial, time, mods_changed, false);
    }

    /// Forward a key event to the focused client, bypassing the active grab, if any.
    ///
    /// This can be used by compositors to prevent infinite loops when a client
    /// with a grab (e.g., fcitx) forwards a key through its own virtual keyboard, which
    /// can be tracked with `InputMethodHandle::keyboard_grab_client`.
    ///
    /// Like [`KeyboardHandle::input_forward`], this doesn't update the xkb state, and
    /// `mods_changed` only controls whether a `modifiers` event is sent along with the
    /// key. While a grab is active the focus doesn't receive modifier updates (they go
    /// to the grab), so the compositor has no way of knowing if the client's modifiers
    /// are stale, and it's safe to pass `true` in this case, since a redundant
    /// `modifiers` event is harmless.
    pub fn input_forward_bypassing_grab(
        &self,
        data: &mut D,
        keycode: Keycode,
        state: KeyState,
        serial: Serial,
        time: InputTime,
        mods_changed: bool,
    ) {
        self.forward(data, keycode, state, serial, time, mods_changed, true);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn forward(
        &self,
        data: &mut D,
        keycode: Keycode,
        state: KeyState,
        serial: Serial,
        time: InputTime,
        mods_changed: bool,
        bypass_grab: bool,
    ) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            let mut inner = handle.inner.lock().unwrap();
            let has_focus = inner.focus.is_some();

            match state {
                KeyState::Pressed => {
                    inner.forwarded_pressed_keys.insert(keycode);
                }
                KeyState::Released => {
                    inner.forwarded_pressed_keys.remove(&keycode);
                    inner.delivered_pressed_keys.remove(&keycode);
                }
            };

            // forward to client if no keybinding is triggered.
            // Modifiers are only sent when the shared seat state actually changed; the client
            // resolves the following key event against them, so they must precede the key (handled
            // in `KeyboardInnerHandle::input`).
            let mods = inner.mods_state;
            let modifiers = mods_changed.then_some(mods);
            drop(inner);
            if bypass_grab {
                DefaultGrab.input(data, handle, keycode, state, modifiers, serial, time);
            } else {
                grab.input(data, handle, keycode, state, modifiers, serial, time);
            }

            if has_focus {
                trace!("Input forwarded to client");
            } else {
                trace!("No client currently focused");
            }
        });
    }
}
