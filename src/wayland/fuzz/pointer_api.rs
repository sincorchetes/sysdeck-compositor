// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The pointer and the touch of the seat of the fuzzer, to be driven by the tests of their handles

use super::{client::FuzzClient, state::FuzzState};
use crate::input::{Seat, pointer::PointerHandle, touch::TouchHandle};

impl FuzzClient {
    /// Runs `f` with the pointer of the seat and the state of the compositor
    #[cfg(test)]
    pub(crate) fn with_pointer<T>(
        &mut self,
        f: impl FnOnce(&PointerHandle<FuzzState>, &mut FuzzState) -> T,
    ) -> T {
        let pointer = self
            .selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer");
        f(&pointer, &mut self.state)
    }

    /// Runs `f` with the touch of the seat and the state of the compositor
    #[cfg(test)]
    pub(crate) fn with_touch<T>(
        &mut self,
        f: impl FnOnce(&TouchHandle<FuzzState>, &mut FuzzState) -> T,
    ) -> T {
        let touch = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        f(&touch, &mut self.state)
    }

    /// The seat of the fuzzer
    #[cfg(test)]
    pub(crate) fn seat(&self) -> Seat<FuzzState> {
        self.selection_seat()
    }
}
