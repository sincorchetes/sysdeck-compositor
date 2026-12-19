// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Keyboard-related types for smithay's input abstraction

use crate::backend::input::{InputTime, KeyState};
use crate::utils::{IsAlive, SERIAL_COUNTER, Serial};
use downcast_rs::{Downcast, impl_downcast};
use std::collections::{HashMap, HashSet};
#[cfg(feature = "wayland_frontend")]
use std::sync::RwLock;
use std::{
    default::Default,
    fmt, io,
    sync::{Arc, Mutex},
};
use thiserror::Error;
use tracing::{debug, info, info_span, instrument, trace};

use xkbcommon::xkb::ffi::XKB_STATE_LAYOUT_EFFECTIVE;
pub use xkbcommon::xkb::{self, ContextFlags, Keycode, Keysym, keysyms};

use super::{Grab, GrabOp, Seat, SeatHandler};

#[cfg(feature = "wayland_frontend")]
use wayland_server::{Resource, Weak};
#[cfg(feature = "wayland_frontend")]
mod keymap_file;
#[cfg(feature = "wayland_frontend")]
pub use keymap_file::{KeymapFile, KeymapFileId};

mod modifiers_state;
pub use modifiers_state::{ModifiersState, SerializedMods};
use modifiers_state::{carry_over_locks, layout_groups};

mod xkb_config;
pub use xkb_config::XkbConfig;

/// Errors that can be encountered when creating a keyboard handler
#[derive(Debug, Error)]
pub enum Error {
    /// libxkbcommon could not load the specified keymap
    #[error("Libxkbcommon could not load the specified keymap")]
    BadKeymap,
    /// Smithay could not create a tempfile to share the keymap with clients
    #[error("Failed to create tempfile to share the keymap: {0}")]
    IoError(io::Error),
}

/// Reference to the XkbLayout in the active keymap.
///
/// The layout may become invalid after calling [`KeyboardHandle::set_xkb_config`]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout(pub xkb::LayoutIndex);

/// Result for key input filtering (see [`KeyboardHandle::input`])
#[derive(Debug)]
pub enum FilterResult<T> {
    /// Forward the given keycode to the client
    Forward,
    /// Do not forward and return value
    Intercept(T),
}

mod grab;
mod handle;
mod handle_ext;
mod handle_grab;
mod handle_input;
mod handle_keymap;
mod handle_state;
#[cfg(all(test, feature = "wayland_frontend"))]
mod handle_tests;
mod inner_handle;
mod internal;
mod kbd_rc;
mod keysym;
mod led;
mod source;
mod target;
mod xkb_context;
mod xkb_state;
#[cfg(test)]
mod xkb_tests;

pub use grab::*;
pub use handle::*;
pub use inner_handle::*;
pub(crate) use internal::*;
pub(crate) use kbd_rc::*;
pub use keysym::*;
pub use led::*;
pub use source::*;
pub use target::*;
pub use xkb_context::*;
pub use xkb_state::*;
