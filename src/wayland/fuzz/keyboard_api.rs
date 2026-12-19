// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The keyboard of the seat of the fuzzer, to be driven by the tests of the keyboard handle

use super::{client::FuzzClient, state::FuzzState};
use crate::input::keyboard::{KeyboardHandle, LedState};

impl FuzzClient {
    /// Runs `f` with the keyboard of the seat and the state of the compositor
    #[cfg(test)]
    pub(crate) fn with_keyboard<T>(
        &mut self,
        f: impl FnOnce(&KeyboardHandle<FuzzState>, &mut FuzzState) -> T,
    ) -> T {
        let keyboard = self
            .selection_seat()
            .get_keyboard()
            .expect("the keyboard of the fuzzer");
        f(&keyboard, &mut self.state)
    }

    /// The LED states the keyboard told the compositor about, oldest first
    #[cfg(test)]
    pub(crate) fn led_changes(&self) -> Vec<LedState> {
        self.state.input.leds.clone()
    }
}
