// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The virtual keyboard object and its request dispatch.

use super::*;

/// User data for ZwpVirtualKeyboardV1
#[derive(Debug)]
pub struct VirtualKeyboardUserData {
    pub(super) data: Arc<VirtualKeyboardData>,
}

#[derive(Debug)]
pub(super) struct VirtualKeyboardData {
    pub(super) seat: WlSeat,
    /// Whether a keymap request was accepted. Even if set, there may still be
    /// no keymap if `no_keymap` was explicitly requested.
    pub(super) has_keymap: AtomicBool,
    pub(super) keymap: Mutex<Option<KeymapFile>>,
    pub(super) pressed_keys: Mutex<Vec<u32>>,
    pub(super) source: KeyboardSource,
}

impl VirtualKeyboardUserData {
    pub(super) fn device(&self, keyboard: &ZwpVirtualKeyboardV1) -> VirtualKeyboardDevice {
        VirtualKeyboardDevice {
            keyboard: keyboard.clone(),
            data: self.data.clone(),
        }
    }
}

impl<D> Dispatch2<ZwpVirtualKeyboardV1, D> for VirtualKeyboardUserData
where
    D: VirtualKeyboardHandler + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        virtual_keyboard: &ZwpVirtualKeyboardV1,
        request: zwp_virtual_keyboard_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zwp_virtual_keyboard_v1::Request::Keymap { format, fd, size } => {
                let keymap = if format == KeymapFormat::NoKeymap as u32 {
                    // Use the current seat keymap to process keycodes.
                    None
                } else if format == KeymapFormat::XkbV1 as u32 {
                    match compile_keymap(fd, size as usize) {
                        Some(keymap) => Some(KeymapFile::new(&keymap)),
                        // Client will get a `no_keymap` error on the next `key`
                        // request if no other keymap requests have succeeded
                        // yet.
                        None => return,
                    }
                } else {
                    // TODO: uncomment this once zwp_virtual_keyboard_v1 is updated
                    // virtual_keyboard.post_error(
                    //     zwp_virtual_keyboard_v1::Error::InvalidKeymapFormat,
                    //     "invalid keymap format",
                    // );
                    warn!("Client sent an unsupported keymap format: {format}");
                    return;
                };

                *self.data.keymap.lock().unwrap() = keymap;
                let added = !self.data.has_keymap.swap(true, Ordering::Relaxed);

                let device = self.device(virtual_keyboard);
                if added {
                    state.process_virtual_keyboard_event(InputEvent::DeviceAdded { device });
                } else {
                    state.process_virtual_keyboard_event(InputEvent::Special(
                        VirtualKeyboardSpecialEvent::KeymapChanged { device },
                    ));
                }
            }
            zwp_virtual_keyboard_v1::Request::Key {
                time,
                key,
                state: key_state,
            } => {
                if !self.data.has_keymap.load(Ordering::Relaxed) {
                    virtual_keyboard.post_error(
                        zwp_virtual_keyboard_v1::Error::NoKeymap,
                        "`key` sent before keymap.",
                    );
                    return;
                }

                // In wlroots, this is passed through if it isn't 0 or 1, but
                // smithay key states are enums, so we need to choose pressed or
                // released (repeated isn't available until wl_keyboard v10).
                let key_state = match key_state {
                    0 => KeyState::Released,
                    // Repeated is sent zero or more times after Pressed and
                    // before Released.
                    // 2 => KeyState::Repeated,
                    _ => KeyState::Pressed,
                };

                // Tracked so `destroyed` can release held keys.
                {
                    let mut pressed = self.data.pressed_keys.lock().unwrap();
                    match key_state {
                        KeyState::Pressed => {
                            if !pressed.contains(&key) {
                                pressed.push(key);
                            }
                        }
                        KeyState::Released => pressed.retain(|pressed| *pressed != key),
                    }
                }

                state.process_virtual_keyboard_event(InputEvent::Keyboard {
                    event: VirtualKeyboardKeyEvent {
                        device: self.device(virtual_keyboard),
                        time,
                        key,
                        state: key_state,
                    },
                });
            }
            zwp_virtual_keyboard_v1::Request::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
            } => {
                if !self.data.has_keymap.load(Ordering::Relaxed) {
                    virtual_keyboard.post_error(
                        zwp_virtual_keyboard_v1::Error::NoKeymap,
                        "`modifiers` sent before keymap.",
                    );
                    return;
                }

                state.process_virtual_keyboard_event(InputEvent::Special(
                    VirtualKeyboardSpecialEvent::Modifiers {
                        device: self.device(virtual_keyboard),
                        mods_depressed,
                        mods_latched,
                        mods_locked,
                        group,
                    },
                ));
            }
            zwp_virtual_keyboard_v1::Request::Destroy => {
                // no-op; the device is removed in `destroyed`
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(&self, state: &mut D, _client: ClientId, virtual_keyboard: &ZwpVirtualKeyboardV1) {
        // The device only exists once a keymap request was accepted.
        if !self.data.has_keymap.load(Ordering::Relaxed) {
            return;
        }

        let device = self.device(virtual_keyboard);

        // A client may destroy the keyboard, or die, with keys still down.
        // Release them here like how libinput does with an unplugged keyboard.
        let pressed = std::mem::take(&mut *self.data.pressed_keys.lock().unwrap());
        let time = InputTime::now().millis();
        for key in pressed.into_iter().rev() {
            state.process_virtual_keyboard_event(InputEvent::Keyboard {
                event: VirtualKeyboardKeyEvent {
                    device: device.clone(),
                    time,
                    key,
                    state: KeyState::Released,
                },
            });
        }

        // Modifiers set through the `modifiers` request are deliberately not
        // cleared since the masks are absolute, and a virtual keyboard using
        // the seat's keymap (either by sending `no_keymap`, or the same one)
        // shares the seat's xkb state, so an all-zero mask would clear
        // modifiers set by other devices. A virtual keyboard with its own
        // keymap doesn't have this problem, since the seat's xkb state is
        // rebuilt when the compositor switches keymaps back.
        //
        // The compositor should reconcile the modifier state itself on
        // DeviceRemoved (e.g., based on the bits the virtual keyboard actually
        // changed).
        state.process_virtual_keyboard_event(InputEvent::DeviceRemoved { device });
    }
}
