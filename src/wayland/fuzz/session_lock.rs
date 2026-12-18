// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The session lock of the compositor of the fuzzer: it locks when asked, unless told to refuse, and gives each lock
//! surface a size

use wayland_server::protocol::wl_output::WlOutput;

use super::{client::FuzzClient, state::FuzzState};
use crate::wayland::session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker};

/// The size the compositor gives to a lock surface
pub(crate) const LOCK_SURFACE_SIZE: (u32, u32) = (64, 48);

/// What the clients asked of the session lock
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LockCall {
    Lock,
    Unlock,
    NewSurface,
}

/// What the compositor keeps for the session lock
#[derive(Default)]
pub(super) struct SessionLock {
    pub(super) calls: Vec<LockCall>,
    /// Whether the compositor does not lock when asked
    pub(super) refuse: bool,
    pub(super) surfaces: Vec<LockSurface>,
}

impl SessionLockHandler for FuzzState {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.tools.session_lock
    }

    fn lock(&mut self, confirmation: SessionLocker) {
        self.lock.calls.push(LockCall::Lock);
        if !self.lock.refuse {
            confirmation.lock();
        }
    }

    fn unlock(&mut self) {
        self.lock.calls.push(LockCall::Unlock);
    }

    fn new_surface(&mut self, surface: LockSurface, _output: WlOutput) {
        self.lock.calls.push(LockCall::NewSurface);
        surface.with_pending_state(|state| state.size = Some(LOCK_SURFACE_SIZE.into()));
        surface.send_configure();
        self.lock.surfaces.push(surface);
    }
}

impl FuzzClient {
    #[cfg(test)]
    pub(crate) fn lock_calls(&self) -> Vec<LockCall> {
        self.state.lock.calls.clone()
    }

    /// The compositor does not lock when asked from now on
    #[cfg(test)]
    pub(crate) fn refuse_locks(&mut self) {
        self.state.lock.refuse = true;
    }

    /// The lock surfaces the compositor was given
    #[cfg(test)]
    pub(crate) fn lock_surfaces(&self) -> Vec<LockSurface> {
        self.state.lock.surfaces.clone()
    }
}
