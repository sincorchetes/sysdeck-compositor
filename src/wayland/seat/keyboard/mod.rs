// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::{cell::RefCell, fmt, sync::Weak};

use tracing::{instrument, trace, warn};
use wayland_server::{
    Client, DisplayHandle, Resource,
    backend::{ClientId, ObjectId},
    protocol::{
        wl_keyboard::{self, KeyState as WlKeyState, WlKeyboard},
        wl_surface::WlSurface,
    },
};

use super::WaylandFocus;
use crate::{
    backend::input::{InputTime, KeyState, Keycode},
    input::{
        Seat, SeatHandler, WeakSeat,
        keyboard::{KbdRc, KeyboardHandle, KeyboardTarget, KeysymHandle, ModifiersState},
    },
    utils::{HookId, Serial, iter::new_locked_obj_iter_from_vec},
    wayland::{
        Dispatch2,
        compositor::{add_destruction_hook, remove_destruction_hook, with_states},
        input_method::InputMethodSeat,
        text_input::TextInputSeat,
    },
};

mod keyboard_dispatch;
mod keyboard_focus;
mod keyboard_handle;
mod keyboard_key_state;
mod keyboard_utils;

pub use keyboard_dispatch::*;
pub use keyboard_utils::*;
