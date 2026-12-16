// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Focus, modifiers, LEDs and repeat info of a keyboard handle

use super::*;

impl<D: SeatHandler + 'static> KeyboardHandle<D> {
    /// Set the current focus of this keyboard
    ///
    /// If the new focus is different from the previous one, any previous focus
    /// will be sent a [`wl_keyboard::Event::Leave`](wayland_server::protocol::wl_keyboard::Event::Leave)
    /// event, and if the new focus is not `None`,
    /// a [`wl_keyboard::Event::Enter`](wayland_server::protocol::wl_keyboard::Event::Enter) event will be sent.
    #[instrument(level = "debug", parent = &self.arc.span, skip(self, data, focus), fields(focus = focus.is_some()))]
    pub fn set_focus(&self, data: &mut D, focus: Option<<D as SeatHandler>::KeyboardFocus>, serial: Serial) {
        self.run_grab_with_inner_handle(data, |data, handle, grab| {
            handle.inner.lock().unwrap().pending_focus.clone_from(&focus);
            grab.set_focus(data, handle, focus, serial);
        });
    }

    /// Return the key codes of the currently pressed keys.
    pub fn pressed_keys(&self) -> HashSet<Keycode> {
        let guard = self.arc.internal.lock().unwrap();
        guard.pressed_keys.clone()
    }

    /// Iterate over the keysyms of the currently pressed keys.
    pub fn with_pressed_keysyms<F, R>(&self, f: F) -> R
    where
        F: FnOnce(Vec<KeysymHandle<'_>>) -> R,
        R: 'static,
    {
        // Not under the `internal` lock: the callback may ask the keyboard for anything.
        let (xkb, pressed_keys) = {
            let guard = self.arc.internal.lock().unwrap();
            (guard.xkb.clone(), guard.pressed_keys.clone())
        };
        let handles = pressed_keys
            .iter()
            .map(|keycode| KeysymHandle {
                xkb: &xkb,
                keycode: *keycode,
            })
            .collect::<Vec<_>>();
        f(handles)
    }

    /// Get the current modifiers state.
    pub fn modifier_state(&self) -> ModifiersState {
        self.arc.internal.lock().unwrap().mods_state
    }

    /// Find a keycode that produces `keysym` at *any* shift level of the currently active
    /// layout, if any.
    ///
    /// Intended for injecting a keysym as a real key through the shared seat *while modifiers are
    /// held* (e.g. a libei `ei_text.keysym` `c` arriving while Ctrl is down, or an uppercase `Y` while
    /// Super is down)
    pub fn keycode_for_keysym(&self, keysym: Keysym) -> Option<Keycode> {
        let guard = self.arc.internal.lock().unwrap();
        let xkb = guard.xkb.lock().unwrap();
        let layout = xkb.state.serialize_layout(XKB_STATE_LAYOUT_EFFECTIVE);
        (xkb.keymap.min_keycode().raw()..=xkb.keymap.max_keycode().raw())
            .map(Keycode::new)
            .find(|&keycode| {
                (0..xkb.keymap.num_levels_for_key(keycode, layout)).any(|level| {
                    xkb.keymap
                        .key_get_syms_by_level(keycode, layout, level)
                        .contains(&keysym)
                })
            })
    }

    /// Set the modifiers state.
    ///
    /// Note that the round-trip from XKB state to serialized form and back to XKB state is lossy,
    /// as documented in [`xkb::State::update_mask`].
    pub fn set_modifier_state(&self, mods_state: ModifiersState) -> u32 {
        let internal = &mut self.arc.internal.lock().unwrap();

        let (leds_changed, led_state, modifiers_changed, serialized) = {
            let state = &mut internal.xkb.lock().unwrap().state;

            let serialized = mods_state.serialize_back(state);

            // Only the modifiers are set: the layout groups stay what they are.
            let (layout_depressed, layout_latched, layout_locked) = layout_groups(state);
            let modifiers_changed = state.update_mask(
                serialized.depressed,
                serialized.latched,
                serialized.locked,
                layout_depressed,
                layout_latched,
                layout_locked,
            );

            // Return early it nothing changed.
            if modifiers_changed == 0 {
                return 0;
            }

            let led_mapping = &internal.led_mapping;
            let mut led_state = internal.led_state;
            let leds_changed = led_state.update_with(state, led_mapping);

            (leds_changed, led_state, modifiers_changed, serialized)
        };

        internal.mods_state = mods_state;
        internal.mods_state.serialized = serialized;

        if leds_changed {
            internal.led_state = led_state;
        }

        modifiers_changed
    }

    /// Advertises changed modifier state using [`KeyboardTarget::modifiers`].
    ///
    /// Use this with [`KeyboardHandle::set_modifier_state`] when necessary.
    pub fn advertise_modifier_state(&self, data: &mut D) {
        let internal = &mut *self.arc.internal.lock().unwrap();

        if let Some((focus, _)) = internal.focus.as_mut() {
            let seat = self.get_seat(data);
            focus.modifiers(&seat, data, internal.mods_state, SERIAL_COUNTER.next_serial());
        };
    }

    /// Get the current led state
    pub fn led_state(&self) -> LedState {
        self.arc.internal.lock().unwrap().led_state
    }

    /// Check if keyboard has focus
    pub fn is_focused(&self) -> bool {
        self.arc.internal.lock().unwrap().focus.is_some()
    }

    /// The repeat info configured for this keyboard, as `(rate, delay)`
    ///
    /// `rate` is in repeats per second, `delay` in milliseconds.
    pub fn repeat_info(&self) -> (i32, i32) {
        let guard = self.arc.internal.lock().unwrap();
        (guard.repeat_rate, guard.repeat_delay)
    }

    /// Change the repeat info configured for this keyboard
    #[instrument(parent = &self.arc.span, skip(self))]
    pub fn change_repeat_info(&self, rate: i32, delay: i32) {
        let mut guard = self.arc.internal.lock().unwrap();
        guard.repeat_delay = delay;
        guard.repeat_rate = rate;
        self.send_repeat_info(&guard);
    }

    /// Send the current repeat info to all bound `wl_keyboard`s
    pub(super) fn send_repeat_info(&self, internal: &KbdInternal<D>) {
        #[cfg(feature = "wayland_frontend")]
        for kbd in &*self.arc.known_kbds.lock().unwrap() {
            let Ok(kbd) = kbd.upgrade() else {
                continue;
            };
            if kbd.version() >= 4 {
                kbd.repeat_info(internal.repeat_rate, internal.repeat_delay);
            }
        }
        #[cfg(not(feature = "wayland_frontend"))]
        let _ = internal;
    }

    /// Access the [`Serial`] of the last `keyboard_enter` event, if that focus is still active.
    ///
    /// In other words this will return `None` again, once a `keyboard_leave` occurred.
    #[cfg(feature = "wayland_frontend")]
    pub fn last_enter(&self) -> Option<Serial> {
        *self.arc.last_enter.lock().unwrap()
    }

    pub(super) fn get_seat(&self, data: &mut D) -> Seat<D> {
        let seat_state = data.seat_state();
        seat_state
            .seats
            .iter()
            .find(|seat| seat.get_keyboard().map(|h| &h == self).unwrap_or(false))
            .cloned()
            .unwrap()
    }
}
