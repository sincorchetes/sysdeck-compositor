// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Asking the kernel whether a state that is not pending yet would be accepted

use super::*;

impl AtomicDrmSurface {
    /// Tests the state `wanted` against `current` with the kernel, with a commit that only tests
    ///
    /// Nothing changes if the kernel refuses it, so the caller can keep what it has.
    pub(super) fn test_wanted(&self, current: &State, wanted: &State) -> Result<(), Error> {
        let test_buffer = self.create_test_buffer(wanted.mode.size(), self.plane)?;
        let plane_config = PlaneState {
            handle: self.plane,
            config: Some(PlaneConfig {
                src: Rectangle::from_size(wanted.mode.size().into()).to_f64(),
                dst: Rectangle::from_size((wanted.mode.size().0 as i32, wanted.mode.size().1 as i32).into()),
                transform: Transform::Normal,
                alpha: 1.0,
                damage_clips: None,
                fb: test_buffer.fb,
                fence: None,
            }),
        };
        self.test_state_internal([plane_config], true, current, wanted)
    }
}
