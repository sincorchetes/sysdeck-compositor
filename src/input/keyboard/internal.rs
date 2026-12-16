// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The internal state of a keyboard

use super::*;

pub(crate) struct KbdInternal<D: SeatHandler> {
    pub(crate) focus: Option<(<D as SeatHandler>::KeyboardFocus, Serial)>,
    pub(super) pending_focus: Option<<D as SeatHandler>::KeyboardFocus>,
    pub(crate) pressed_keys: HashSet<Keycode>,
    pub(crate) key_sources: HashMap<Keycode, HashSet<KeyboardSource>>,
    pub(crate) forwarded_pressed_keys: HashSet<Keycode>,
    /// Keys that the focused client considers pressed
    ///
    /// Unlike `forwarded_pressed_keys`, this excludes presses swallowed by a grab.
    /// Updated on focus change as well, as the new focus receives the held keys in `enter`.
    pub(super) delivered_pressed_keys: HashSet<Keycode>,
    pub(crate) mods_state: ModifiersState,
    pub(super) xkb: Arc<Mutex<Xkb>>,
    pub(crate) repeat_rate: i32,
    pub(crate) repeat_delay: i32,
    pub(super) led_mapping: LedMapping,
    pub(crate) led_state: LedState,
}

// focus_hook does not implement debug, so we have to impl Debug manually
impl<D: SeatHandler> fmt::Debug for KbdInternal<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KbdInternal")
            .field("focus", &self.focus)
            .field("pending_focus", &self.pending_focus)
            .field("pressed_keys", &self.pressed_keys)
            .field("forwarded_pressed_keys", &self.forwarded_pressed_keys)
            .field("delivered_pressed_keys", &self.delivered_pressed_keys)
            .field("mods_state", &self.mods_state)
            .field("xkb", &self.xkb)
            .field("repeat_rate", &self.repeat_rate)
            .field("repeat_delay", &self.repeat_delay)
            .finish()
    }
}

impl<D: SeatHandler + 'static> KbdInternal<D> {
    pub(super) fn new(
        xkb_config: XkbConfig<'_>,
        repeat_rate: i32,
        repeat_delay: i32,
        context_flags: ContextFlags,
    ) -> Result<KbdInternal<D>, ()> {
        // we create a new context for each keyboard because libxkbcommon is actually NOT threadsafe
        // so confining it inside the KbdInternal allows us to use Rusts mutability rules to make
        // sure nothing goes wrong.
        //
        // FIXME: This is an issue with the xkbcommon-rs crate that does not reflect this
        // non-threadsafety properly.
        let context = xkb::Context::new(context_flags);
        let keymap = xkb_config.compile_keymap(&context)?;
        let state = xkb::State::new(&keymap);
        let led_mapping = LedMapping::from_keymap(&keymap);
        let led_state = LedState::from_state(&state, &led_mapping);
        Ok(KbdInternal {
            focus: None,
            pending_focus: None,
            pressed_keys: HashSet::new(),
            key_sources: HashMap::new(),
            forwarded_pressed_keys: HashSet::new(),
            delivered_pressed_keys: HashSet::new(),
            mods_state: ModifiersState::default(),
            xkb: Arc::new(Mutex::new(Xkb {
                context,
                keymap,
                state,
            })),
            repeat_rate,
            repeat_delay,
            led_mapping,
            led_state,
        })
    }

    // Feed a key event from `source` into the shared seat state. Returns
    // `(modifiers_changed, leds_changed, is_transition)`.
    //
    // `is_transition` is `true` only when this event actually changes the combined pressed set
    // i.e. the first source to press a keycode, or the last source to release it.
    pub(super) fn key_input(
        &mut self,
        source: KeyboardSource,
        keycode: Keycode,
        state: KeyState,
    ) -> (bool, bool, bool) {
        // track pressed keys per source, the seat xkb only follows the *combined* set
        let direction = match state {
            KeyState::Pressed => {
                let holders = self.key_sources.entry(keycode).or_default();
                let was_held = !holders.is_empty();
                holders.insert(source);
                if was_held {
                    // already down from another source: absorb
                    return (false, false, false);
                }
                self.pressed_keys.insert(keycode);
                xkb::KeyDirection::Down
            }
            KeyState::Released => {
                match self.key_sources.get_mut(&keycode) {
                    Some(holders) => {
                        holders.remove(&source);
                        if !holders.is_empty() {
                            // still held by another source: absorb
                            return (false, false, false);
                        }
                        self.key_sources.remove(&keycode);
                        self.pressed_keys.remove(&keycode);
                        xkb::KeyDirection::Up
                    }
                    // not tracked as held: absorb
                    None => return (false, false, false),
                }
            }
        };

        // update state
        // Offset the keycode by 8, as the evdev XKB rules reflect X's
        // broken keycode system, which starts at 8.
        let mut xkb = self.xkb.lock().unwrap();
        let state_components = xkb.state.update_key(keycode, direction);
        let modifiers_changed = state_components != 0;
        if modifiers_changed {
            self.mods_state.update_with(&xkb.state);
        }
        let leds_changed = self.led_state.update_with(&xkb.state, &self.led_mapping);
        (modifiers_changed, leds_changed, true)
    }

    /// Release every keycode currently held by `source`, as if the source sent a release for
    /// each. A keycode only actually transitions up (and gets forwarded) if no other source is
    /// still holding it. Returns the keycodes that transitioned up, so the caller can forward
    /// the releases to the focused client.
    pub(super) fn release_source_keys(&mut self, source: KeyboardSource) -> Vec<Keycode> {
        let held: Vec<Keycode> = self
            .key_sources
            .iter()
            .filter(|(_, holders)| holders.contains(&source))
            .map(|(keycode, _)| *keycode)
            .collect();
        let mut transitioned = Vec::new();
        for keycode in held {
            let (_, _, is_transition) = self.key_input(source, keycode, KeyState::Released);
            if is_transition {
                transitioned.push(keycode);
            }
        }
        transitioned
    }

    /// The forwarded held keys and modifier state to announce to a newly-focused target on a
    /// focus change, from the seat's shared state.
    pub(super) fn focus_enter_state(&self) -> (Vec<KeysymHandle<'_>>, ModifiersState) {
        (
            self.forwarded_pressed_keys
                .iter()
                .map(|keycode| KeysymHandle {
                    xkb: &self.xkb,
                    keycode: *keycode,
                })
                .collect(),
            self.mods_state,
        )
    }
}
