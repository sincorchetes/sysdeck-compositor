// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use xkbcommon::xkb;

/// Represents the current state of the keyboard modifiers
///
/// Each field of this struct represents a modifier and is `true` if this modifier is active.
///
/// For some modifiers, this means that the key is currently pressed, others are toggled/locked
/// (like caps lock).
///
/// **Note:** The XKB state should usually be the single source of truth, and the
/// serialization is lossy and will not survive round trips. This is documented in
/// [`xkb::State::update_mask`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ModifiersState {
    /// The "control" key
    pub ctrl: bool,
    /// The "alt" key
    pub alt: bool,
    /// The "shift" key
    pub shift: bool,
    /// The "Caps lock" key
    pub caps_lock: bool,
    /// The "logo" key
    ///
    /// Also known as the "windows" key on most keyboards
    pub logo: bool,
    /// The "Num lock" key
    pub num_lock: bool,
    /// The "ISO level 3 shift" key
    ///
    /// Also known as the "AltGr" key
    pub iso_level3_shift: bool,

    /// The "ISO level 5 shift" key
    pub iso_level5_shift: bool,

    /// Cached serialized modifier state, e.g. for sending in `wl_keyboard.modifiers`.
    ///
    /// Note that this may have outdated information compared to the other fields, and that
    /// this is not updated in [`ModifiersState::serialize_back`].
    pub serialized: SerializedMods,
}

impl ModifiersState {
    /// Updates the high-level modifiers state from an XKB state.
    ///
    /// **Note:** The XKB state should usually be the single source of truth, and the
    /// serialization is lossy and will not survive round trips. This is documented in
    /// [`xkb::State::update_mask`].
    pub fn update_with(&mut self, state: &xkb::State) {
        self.ctrl = state.mod_name_is_active(&xkb::MOD_NAME_CTRL, xkb::STATE_MODS_EFFECTIVE);
        self.alt = state.mod_name_is_active(&xkb::MOD_NAME_ALT, xkb::STATE_MODS_EFFECTIVE);
        self.shift = state.mod_name_is_active(&xkb::MOD_NAME_SHIFT, xkb::STATE_MODS_EFFECTIVE);
        self.caps_lock = state.mod_name_is_active(&xkb::MOD_NAME_CAPS, xkb::STATE_MODS_EFFECTIVE);
        self.logo = state.mod_name_is_active(&xkb::MOD_NAME_LOGO, xkb::STATE_MODS_EFFECTIVE);
        self.num_lock = state.mod_name_is_active(&xkb::MOD_NAME_NUM, xkb::STATE_MODS_EFFECTIVE);
        self.iso_level3_shift =
            state.mod_name_is_active(&xkb::MOD_NAME_ISO_LEVEL3_SHIFT, xkb::STATE_MODS_EFFECTIVE);
        self.iso_level5_shift = state.mod_name_is_active(&xkb::MOD_NAME_MOD3, xkb::STATE_MODS_EFFECTIVE);
        self.serialized = serialize_modifiers(state);
    }

    /// Serializes the high-level modifiers state to be sent to XKB e.g. in
    /// `wl_keyboard.modifiers`.
    ///
    /// **Note:** The XKB state should usually be the single source of truth, and the
    /// serialization is lossy and will not survive round trips. This is documented in
    /// [`xkb::State::update_mask`].
    ///
    /// Note that cached serialized state is stored in [`ModifiersState::serialized`], but it may
    /// have outdated information. This function ignores that field. You should update the cached
    /// serialized state after using this function, like so:
    ///
    /// ```no_run
    /// use sysdeck_compositor::input::keyboard::ModifiersState;
    ///
    /// let mut mods_state: ModifiersState;
    /// # mods_state = todo!();
    /// # let xkb_state = todo!();
    ///
    /// // Update the information
    /// mods_state.ctrl = true;
    ///
    /// // Serialize e.g. for sending in `wl_keyboard.modifiers`
    /// let serialized = mods_state.serialize_back(&xkb_state);
    ///
    /// // Update the cached serialized state
    /// mods_state.serialized = serialized;
    /// ```
    pub fn serialize_back(&self, state: &xkb::State) -> SerializedMods {
        let keymap = state.get_keymap();

        let mut locked: u32 = 0;
        let mut depressed: u32 = 0;

        if self.caps_lock {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_CAPS);
            if index != xkb::MOD_INVALID {
                locked |= 1 << index;
            }
        }
        if self.num_lock {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_NUM);
            if index != xkb::MOD_INVALID {
                locked |= 1 << index;
            }
        }
        if self.ctrl {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_CTRL);
            if index != xkb::MOD_INVALID {
                depressed |= 1 << index;
            }
        }
        if self.alt {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_ALT);
            if index != xkb::MOD_INVALID {
                depressed |= 1 << index;
            }
        }
        if self.shift {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_SHIFT);
            if index != xkb::MOD_INVALID {
                depressed |= 1 << index;
            }
        }
        if self.logo {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_LOGO);
            if index != xkb::MOD_INVALID {
                depressed |= 1 << index;
            }
        }
        if self.iso_level3_shift {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_ISO_LEVEL3_SHIFT);
            if index != xkb::MOD_INVALID {
                depressed |= 1 << index;
            }
        }
        if self.iso_level5_shift {
            let index = keymap.mod_get_index(&xkb::MOD_NAME_MOD3);
            if index != xkb::MOD_INVALID {
                depressed |= 1 << index;
            }
        }

        let layout_effective = state.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE);

        SerializedMods {
            depressed,
            latched: 0,
            locked,
            layout_effective,
        }
    }
}

/// Serialized modifier state
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SerializedMods {
    /// Depressed modifiers
    pub depressed: u32,
    /// Latched modifiers
    pub latched: u32,
    /// Locked modifiers
    pub locked: u32,
    /// Effective keyboard layout
    pub layout_effective: u32,
}

/// The depressed, latched and locked layout groups of a state, as `update_mask` takes them
pub(super) fn layout_groups(state: &xkb::State) -> (u32, u32, u32) {
    (
        state.serialize_layout(xkb::STATE_LAYOUT_DEPRESSED),
        state.serialize_layout(xkb::STATE_LAYOUT_LATCHED),
        state.serialize_layout(xkb::STATE_LAYOUT_LOCKED),
    )
}

/// Gives `new`, a state built for another keymap whose pressed keys were replayed, the locks of
/// `old`: Caps Lock, Num Lock and the locked layout group. A rebuilt state has none of them, which
/// would turn them off whenever the layout or the configuration changes.
pub(super) fn carry_over_locks(old: &xkb::State, new: &mut xkb::State) {
    let (old_keymap, new_keymap) = (old.get_keymap(), new.get_keymap());
    let old_locked = old.serialize_mods(xkb::STATE_MODS_LOCKED);
    let mut locked = 0u32;
    for name in [xkb::MOD_NAME_CAPS, xkb::MOD_NAME_NUM] {
        let (from, to) = (old_keymap.mod_get_index(&name), new_keymap.mod_get_index(&name));
        if from == xkb::MOD_INVALID || to == xkb::MOD_INVALID {
            continue;
        }
        let was_locked = 1u32.checked_shl(from).is_some_and(|bit| old_locked & bit != 0);
        locked |= 1u32.checked_shl(to).filter(|_| was_locked).unwrap_or(0);
    }
    let layouts = new_keymap.num_layouts();
    let layout_locked = old
        .serialize_layout(xkb::STATE_LAYOUT_LOCKED)
        .min(layouts.saturating_sub(1));
    let (layout_depressed, layout_latched, _) = layout_groups(new);
    new.update_mask(
        new.serialize_mods(xkb::STATE_MODS_DEPRESSED),
        new.serialize_mods(xkb::STATE_MODS_LATCHED),
        locked,
        layout_depressed,
        layout_latched,
        layout_locked,
    );
}

fn serialize_modifiers(state: &xkb::State) -> SerializedMods {
    let depressed = state.serialize_mods(xkb::STATE_MODS_DEPRESSED);
    let latched = state.serialize_mods(xkb::STATE_MODS_LATCHED);
    let locked = state.serialize_mods(xkb::STATE_MODS_LOCKED);
    let layout_effective = state.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE);

    SerializedMods {
        depressed,
        latched,
        locked,
        layout_effective,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rebuilt_state_keeps_caps_lock_and_the_locked_layout() {
        let (Some(mut old), Some(mut new)) = (two_layouts(), two_layouts()) else {
            return;
        };
        let caps = old.get_keymap().mod_get_index(&xkb::MOD_NAME_CAPS);
        old.update_mask(0, 0, 1 << caps, 0, 0, 1);
        carry_over_locks(&old, &mut new);
        let caps = new.get_keymap().mod_get_index(&xkb::MOD_NAME_CAPS);
        assert_eq!(new.serialize_mods(xkb::STATE_MODS_LOCKED), 1 << caps);
        assert_eq!(new.serialize_layout(xkb::STATE_LAYOUT_LOCKED), 1);
    }

    #[test]
    fn a_locked_layout_the_new_keymap_lacks_is_clamped_to_its_last() {
        let (Some(mut old), Some(mut new)) = (two_layouts(), one_layout()) else {
            return;
        };
        old.update_mask(0, 0, 0, 0, 0, 1);
        carry_over_locks(&old, &mut new);
        assert_eq!(new.serialize_layout(xkb::STATE_LAYOUT_LOCKED), 0);
    }

    fn one_layout() -> Option<xkb::State> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap =
            xkb::Keymap::new_from_names(&context, "", "", "us", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)?;
        Some(xkb::State::new(&keymap))
    }

    fn two_layouts() -> Option<xkb::State> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap =
            xkb::Keymap::new_from_names(&context, "", "", "us,de", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)?;
        Some(xkb::State::new(&keymap))
    }

    #[test]
    fn the_locked_layout_group_is_read_back_as_locked() {
        let Some(mut state) = two_layouts() else {
            return; // no xkb data on this machine
        };
        state.update_mask(0, 0, 0, 0, 0, 1);
        assert_eq!(layout_groups(&state), (0, 0, 1));
    }

    #[test]
    fn setting_modifiers_with_these_groups_keeps_the_locked_layout() {
        let Some(mut state) = two_layouts() else {
            return;
        };
        state.update_mask(0, 0, 0, 0, 0, 1);
        let (depressed, latched, locked) = layout_groups(&state);
        state.update_mask(0, 0, 0, depressed, latched, locked);
        assert_eq!(state.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE), 1);
    }
}
