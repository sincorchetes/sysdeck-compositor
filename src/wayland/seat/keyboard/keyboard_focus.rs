// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Focus handling of keyboard targets.

use super::*;

// WeakSeat doesn't implement `Hash`, but we don't expect a lot of seats anyway,
// so a vector with linear comparison is fine actually.
pub(crate) struct FocusDestroyHook<D: SeatHandler + 'static>(RefCell<Vec<(WeakSeat<D>, HookId)>>);

impl<D: SeatHandler + 'static> FocusDestroyHook<D> {
    pub fn insert(&self, seat: &Seat<D>, hook_id: HookId) -> Option<HookId> {
        let mut set = self.0.borrow_mut();
        set.retain(|(seat, _)| seat.upgrade().is_some());

        if let Some((_, hook)) = set
            .iter_mut()
            .find(|(s, _)| s.upgrade().is_some_and(|s| &s == seat))
        {
            Some(std::mem::replace(hook, hook_id))
        } else {
            set.push((seat.downgrade(), hook_id));
            None
        }
    }

    pub fn remove(&self, seat: &Seat<D>) -> Option<HookId> {
        let mut set = self.0.borrow_mut();
        set.retain(|(seat, _)| seat.upgrade().is_some());
        set.iter()
            .position(|(s, _)| s.upgrade().is_some_and(|s| &s == seat))
            .map(|pos| set.remove(pos).1)
    }
}

impl<D: SeatHandler + 'static> Default for FocusDestroyHook<D> {
    fn default() -> Self {
        FocusDestroyHook(RefCell::new(Vec::new()))
    }
}

pub(crate) fn enter_internal<D: SeatHandler + 'static>(
    surface: &WlSurface,
    seat: &Seat<D>,
    state: &mut D,
    keys: impl Iterator<Item = Keycode>,
    serial: Serial,
) {
    if let Some(keyboard) = seat.get_keyboard() {
        *keyboard.arc.last_enter.lock().unwrap() = Some(serial);
    }
    let serialized_keys = serialize_pressed_keys(keys);
    for_each_focused_kbds(seat, surface, |kbd| {
        kbd.enter(serial.into(), surface, serialized_keys.clone())
    });

    let seat_clone = seat.clone();
    let hook_id = add_destruction_hook::<D, _>(surface, move |_, surface| {
        if let Some(client) = surface.client() {
            // The keyboard capability may have been removed since the focus.
            let Some(keyboard) = seat_clone.get_keyboard() else {
                return;
            };
            let inner = keyboard.arc.known_kbds.lock().unwrap();
            for kbd in &*inner {
                let Ok(kbd) = kbd.upgrade() else {
                    continue;
                };

                if kbd.client().is_some_and(|c| c == client) {
                    kbd.leave(serial.into(), surface);
                }
            }
        }
    });
    if let Some(old_hook_id) = with_states(surface, |states| {
        states
            .data_map
            .get_or_insert::<FocusDestroyHook<D>, _>(Default::default)
            .insert(seat, hook_id)
    }) {
        remove_destruction_hook(surface, &old_hook_id);
    }

    let text_input = seat.text_input();
    let input_method = seat.input_method();

    if input_method.has_instance() {
        input_method.deactivate_input_method(state);
    }

    // NOTE: Always set focus regardless whether the client actually has the
    // text-input global bound due to clients doing lazy global binding.
    text_input.set_focus(Some(surface.clone()));

    // Notify on `enter` once we have an actual IME, or while the compositor is itself acting
    // as the input method for this seat.
    if input_method.has_instance() || text_input.compositor_input_method() {
        text_input.enter();
    }
}

impl<D: SeatHandler + 'static> KeyboardTarget<D> for WlSurface {
    fn enter(&self, seat: &Seat<D>, state: &mut D, keys: Vec<KeysymHandle<'_>>, serial: Serial) {
        enter_internal(self, seat, state, keys.iter().map(|h| h.raw_code()), serial)
    }

    fn leave(&self, seat: &Seat<D>, state: &mut D, serial: Serial) {
        if let Some(keyboard) = seat.get_keyboard() {
            *keyboard.arc.last_enter.lock().unwrap() = None;
        }
        for_each_focused_kbds(seat, self, |kbd| kbd.leave(serial.into(), self));
        if let Some(hook_id) = with_states(self, |states| {
            states
                .data_map
                .get::<FocusDestroyHook<D>>()
                .and_then(|hook| hook.remove(seat))
        }) {
            remove_destruction_hook(self, &hook_id);
        };

        let text_input = seat.text_input();
        let input_method = seat.input_method();

        if input_method.has_instance() {
            input_method.deactivate_input_method(state);
        }
        // Send `leave` for a real IME or while the compositor is acting as the input method.
        if input_method.has_instance() || text_input.compositor_input_method() {
            text_input.leave();
        }

        text_input.set_focus(None);
    }

    fn key(
        &self,
        seat: &Seat<D>,
        _data: &mut D,
        key: KeysymHandle<'_>,
        state: KeyState,
        serial: Serial,
        time: InputTime,
    ) {
        let Some(code) = evdev_code(key.raw_code()) else {
            return;
        };
        for_each_focused_kbds(seat, self, |kbd| {
            kbd.key(serial.into(), time.millis(), code, state.into())
        })
    }

    fn modifiers(&self, seat: &Seat<D>, _data: &mut D, modifiers: ModifiersState, serial: Serial) {
        for_each_focused_kbds(seat, self, |kbd| {
            let modifiers = modifiers.serialized;
            kbd.modifiers(
                serial.into(),
                modifiers.depressed,
                modifiers.latched,
                modifiers.locked,
                modifiers.layout_effective,
            );
        })
    }
}
