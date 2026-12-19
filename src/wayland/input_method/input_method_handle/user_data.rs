// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! User data of an input method object and its request dispatch.

use super::*;

/// User data of ZwpInputMethodV2 object
pub struct InputMethodUserData<D: SeatHandler> {
    pub(in crate::wayland::input_method) handle: InputMethodHandle,
    pub(crate) text_input_handle: TextInputHandle,
    /// `None` when the seat is gone or has no keyboard: the input method is then inert.
    pub(crate) keyboard_handle: Option<KeyboardHandle<D>>,
    pub(crate) popup_geometry_callback: fn(&D, &WlSurface) -> Rectangle<i32, Logical>,
    pub(crate) new_popup: fn(&mut D, PopupSurface),
    pub(crate) popup_repositioned: fn(&mut D, PopupSurface),
    pub(crate) dismiss_popup: fn(&mut D, PopupSurface),
}

impl<D: SeatHandler> fmt::Debug for InputMethodUserData<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputMethodUserData")
            .field("handle", &self.handle)
            .field("text_input_handle", &self.text_input_handle)
            .field("keyboard_handle", &self.keyboard_handle)
            .finish()
    }
}

impl<D> Dispatch2<ZwpInputMethodV2, D> for InputMethodUserData<D>
where
    D: Dispatch<ZwpInputPopupSurfaceV2, InputMethodPopupSurfaceUserData>,
    D: Dispatch<ZwpInputMethodKeyboardGrabV2, InputMethodKeyboardUserData<D>>,
    D: SeatHandler,
    D: InputMethodHandler,
    <D as SeatHandler>::KeyboardFocus: WaylandFocus,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        seat: &ZwpInputMethodV2,
        request: zwp_input_method_v2::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        // An inert newcomer drives nothing, but new-id requests must still init a child.
        let Some(keyboard_handle) = self
            .keyboard_handle
            .as_ref()
            .filter(|_| self.handle.is_active_instance(seat))
        else {
            match request {
                zwp_input_method_v2::Request::GetInputPopupSurface { id, .. } => {
                    data_init.init(
                        id,
                        InputMethodPopupSurfaceUserData {
                            alive_tracker: AliveTracker::default(),
                        },
                    );
                }
                zwp_input_method_v2::Request::GrabKeyboard { keyboard } => {
                    let keyboard_grab = self.handle.inner.lock().unwrap().keyboard_grab.clone();
                    data_init.init(
                        keyboard,
                        InputMethodKeyboardUserData {
                            handle: keyboard_grab,
                            keyboard_handle: self.keyboard_handle.clone(),
                        },
                    );
                }
                _ => {}
            }
            return;
        };
        match request {
            zwp_input_method_v2::Request::CommitString { text } => {
                self.text_input_handle.with_active_text_input(|ti, _surface| {
                    ti.commit_string(Some(text.clone()));
                });
            }
            zwp_input_method_v2::Request::SetPreeditString {
                text,
                cursor_begin,
                cursor_end,
            } => {
                self.text_input_handle.with_active_text_input(|ti, _surface| {
                    ti.preedit_string(Some(text.clone()), cursor_begin, cursor_end);
                });
            }
            zwp_input_method_v2::Request::DeleteSurroundingText {
                before_length,
                after_length,
            } => {
                self.text_input_handle.with_active_text_input(|ti, _surface| {
                    ti.delete_surrounding_text(before_length, after_length);
                });
            }
            zwp_input_method_v2::Request::Commit { serial } => {
                let current_serial = self
                    .handle
                    .inner
                    .lock()
                    .unwrap()
                    .instance
                    .as_ref()
                    .map(|i| i.serial)
                    .unwrap_or(0);

                self.text_input_handle.done(serial != current_serial);
            }
            zwp_input_method_v2::Request::GetInputPopupSurface { id, surface } => {
                if compositor::give_role(&surface, INPUT_POPUP_SURFACE_ROLE).is_err()
                    && compositor::get_role(&surface) != Some(INPUT_POPUP_SURFACE_ROLE)
                {
                    // Protocol requires this raise an error, but doesn't define an error enum
                    seat.post_error(0u32, "Surface already has a role.");
                    return;
                }

                // The popup is shown only while the input method is active, that is while a
                // text input of the focused client is enabled; `activate_input_method` gives it
                // its parent then.
                let mut active = false;
                self.text_input_handle
                    .with_active_text_input(|_, _| active = true);
                let parent = match self.text_input_handle.focus().filter(|_| active) {
                    Some(parent) => {
                        let location = state.parent_geometry(&parent);
                        Some(PopupParent {
                            surface: parent,
                            location,
                        })
                    }
                    None => None,
                };
                let mut input_method = self.handle.inner.lock().unwrap();

                let instance = data_init.init(
                    id,
                    InputMethodPopupSurfaceUserData {
                        alive_tracker: AliveTracker::default(),
                    },
                );
                let popup_rect = Arc::new(Mutex::new(input_method.popup_handle.rectangle));
                let popup = PopupSurface::new(instance, surface, popup_rect, parent);
                input_method.popup_handle.surface = Some(popup.clone());
                if popup.get_parent().is_some() {
                    state.new_popup(popup);
                }
            }
            zwp_input_method_v2::Request::GrabKeyboard { keyboard } => {
                let input_method = self.handle.inner.lock().unwrap();
                keyboard_handle.set_grab(
                    state,
                    input_method.keyboard_grab.clone(),
                    SERIAL_COUNTER.next_serial(),
                );
                let instance = data_init.init(
                    keyboard,
                    InputMethodKeyboardUserData {
                        handle: input_method.keyboard_grab.clone(),
                        keyboard_handle: Some(keyboard_handle.clone()),
                    },
                );
                let mut keyboard = input_method.keyboard_grab.inner.lock().unwrap();
                keyboard.grab = Some(instance.clone());
                keyboard.text_input_handle = self.text_input_handle.clone();
                let guard = keyboard_handle.arc.internal.lock().unwrap();
                instance.repeat_info(guard.repeat_rate, guard.repeat_delay);
                let keymap_file = keyboard_handle.arc.keymap.lock().unwrap();
                let res = keymap_file.with_fd(false, |fd, size| {
                    instance.keymap(KeymapFormat::XkbV1, fd, size as u32);
                });

                if let Err(err) = res {
                    warn!(err = ?err, "Failed to send keymap to client");
                } else {
                    keyboard.keymap_id = Some(keymap_file.id());

                    // Modifiers can be latched when taking the grab, thus we must send them to keep
                    // them in sync.
                    let mods = guard.mods_state.serialized;
                    instance.modifiers(
                        SERIAL_COUNTER.next_serial().into(),
                        mods.depressed,
                        mods.latched,
                        mods.locked,
                        mods.layout_effective,
                    );
                }
            }
            zwp_input_method_v2::Request::Destroy => {
                // Nothing to do
            }
            _ => unreachable!(),
        }
    }

    fn destroyed(&self, state: &mut D, _client: ClientId, input_method: &ZwpInputMethodV2) {
        // Only the active instance leaving frees the seat.
        if !self.handle.is_active_instance(input_method) {
            return;
        }
        let (grab, popup) = {
            let mut inner = self.handle.inner.lock().unwrap();
            inner.instance = None;
            (inner.keyboard_grab.clone(), inner.popup_handle.surface.take())
        };

        // The keyboard grab and the popup are children of the input method: they go with it, or
        // the keys would keep going to a grab that nobody drives and the popup would stay shown.
        let grabbed = {
            let mut grab = grab.inner.lock().unwrap();
            grab.keymap_id = None;
            grab.grab.take().is_some()
        };
        if let Some(keyboard_handle) = self.keyboard_handle.as_ref().filter(|_| grabbed) {
            keyboard_handle.unset_grab(state);
        }
        if let Some(popup) = popup.filter(|popup| popup.get_parent().is_some()) {
            (self.dismiss_popup)(state, popup);
        }
        self.text_input_handle.leave();
    }
}
