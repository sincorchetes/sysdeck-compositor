// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Methods of the keyboard handle that need the Wayland frontend

use super::*;

#[cfg(feature = "wayland_frontend")]
impl<D> KeyboardHandle<D>
where
    D: SeatHandler + 'static,
    <D as SeatHandler>::KeyboardFocus: crate::wayland::seat::WaylandFocus,
{
    /// Inject a batch of keysyms as text into the currently focused client (KWin-style).
    ///
    /// This is a helper/fallback: a compositor should prefer delivering text through the
    /// text-input protocol (`zwp_text_input_v3::commit_string`) when a text-input client is
    /// focused, and fall back to this for clients that aren't (terminals, games, ...).
    ///
    /// Builds a throwaway keymap that binds each keysym to its own spare keycode at base level
    /// (so no modifiers are ever needed), hands that keymap to clients, taps each keycode on the
    /// focused client, then restores the seat keymap. The compositor's own seat xkb state is
    /// **never** touched, so shortcut handling and physical-keyboard state are unaffected.
    /// `modifiers(0)` accompanies the injection keymap so any modifier the seat currently holds
    /// (e.g. a physically-held Shift) doesn't alter the injected characters.
    pub fn inject_text_keysyms(&self, data: &mut D, keysyms: &[Keysym], time: InputTime) {
        const FIRST: u32 = 9;
        let mut keycode_decls = String::new();
        let mut symbol_decls = String::new();
        let mut codes = Vec::with_capacity(keysyms.len());
        for (i, keysym) in keysyms.iter().enumerate() {
            let code = FIRST + i as u32;
            if code > 255 {
                break;
            }
            let name = xkb::keysym_get_name(*keysym);
            if name.is_empty() || name == "NoSymbol" {
                continue;
            }
            keycode_decls.push_str(&format!("    <K{code}> = {code};\n"));
            symbol_decls.push_str(&format!("    key <K{code}> {{ [ {name} ] }};\n"));
            codes.push(Keycode::new(code));
        }
        if codes.is_empty() {
            return;
        }

        let custom = format!(
            "xkb_keymap {{\n\
             xkb_keycodes \"custom\" {{\n    minimum = 8;\n    maximum = 255;\n{keycode_decls}}};\n\
             xkb_types \"(custom)\" {{ include \"complete\" }};\n\
             xkb_compatibility \"custom\" {{ include \"complete\" }};\n\
             xkb_symbols \"custom\" {{\n{symbol_decls}}};\n\
             }};\n"
        );

        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let Some(keymap) = xkb::Keymap::new_from_string(
            &context,
            custom,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        ) else {
            return;
        };
        let xkb = Mutex::new(Xkb {
            state: xkb::State::new(&keymap),
            keymap,
            context,
        });
        let injection_keymap = KeymapFile::new(&xkb.lock().unwrap().keymap);

        let seat = self.get_seat(data);
        let mut guard = self.arc.internal.lock().unwrap();
        if guard.focus.is_none() {
            return;
        }
        let seat_mods = guard.mods_state;

        // Switch the focused client to the injection keymap (with no modifiers), then tap keys.
        {
            let focus = guard.focus.as_mut().map(|(focus, _)| focus);
            self.send_keymap(data, &focus, &injection_keymap, ModifiersState::default());
        }
        for keycode in codes {
            let press = SERIAL_COUNTER.next_serial();
            let release = SERIAL_COUNTER.next_serial();
            if let Some((focus, _)) = guard.focus.as_mut() {
                let handle = KeysymHandle { xkb: &xkb, keycode };
                focus.key(&seat, data, handle, KeyState::Pressed, press, time);
            }
            if let Some((focus, _)) = guard.focus.as_mut() {
                let handle = KeysymHandle { xkb: &xkb, keycode };
                focus.key(&seat, data, handle, KeyState::Released, release, time);
            }
            // We just sent Released, so protocol wise it can no longer be considered as pressed,
            // even tho on the real keyboard nothing happened
            guard.delivered_pressed_keys.remove(&keycode);
        }

        // Restore the seat keymap (and the seat's real modifier state) to the client.
        let seat_keymap = self.arc.keymap.lock().unwrap();
        let focus = guard.focus.as_mut().map(|(focus, _)| focus);
        self.send_keymap(data, &focus, &seat_keymap, seat_mods);
    }
}

impl<D> KeyboardHandle<D>
where
    D: SeatHandler,
    <D as SeatHandler>::KeyboardFocus: Clone,
{
    /// Retrieve the current keyboard focus
    pub fn current_focus(&self) -> Option<<D as SeatHandler>::KeyboardFocus> {
        self.arc
            .internal
            .lock()
            .unwrap()
            .focus
            .clone()
            .map(|(focus, _)| focus)
    }
}
