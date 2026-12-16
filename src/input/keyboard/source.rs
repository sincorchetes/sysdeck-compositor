// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The sources of keyboard events

/// Identifies which input source a key event comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardSource {
    /// The physical keyboard(s) driven directly by the compositor's input backend.
    Physical,
    /// An auxiliary input source (e.g. a `zwp_virtual_keyboard_v1` instance or a libei
    /// connection), distinguished by a compositor-assigned opaque id.
    Auxiliary(u64),
}

impl KeyboardSource {
    /// The default source used by [`KeyboardHandle::input`] (the physical keyboard).
    pub const MAIN: KeyboardSource = KeyboardSource::Physical;

    /// Mint a fresh, process-unique auxiliary source.
    pub fn new_auxiliary() -> Self {
        static NEXT_AUX_SOURCE: portable_atomic::AtomicU64 = portable_atomic::AtomicU64::new(1);
        KeyboardSource::Auxiliary(NEXT_AUX_SOURCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}
