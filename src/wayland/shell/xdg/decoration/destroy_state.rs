// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tracks a decoration object that was destroyed until the commit that applies it

use wayland_server::DisplayHandle;

use crate::wayland::compositor::{Cacheable, MultiCache};

#[derive(Default, Debug, Clone, Copy, Eq, PartialEq)]
pub(super) enum DecorationDestroyStateMachine {
    #[default]
    Idle,
    DestroyWaitingForCommit,
    DestroyCommitted,
}

impl DecorationDestroyStateMachine {
    pub(super) fn set_idle(cached_state: &MultiCache) {
        *cached_state.get::<DecorationDestroyStateMachine>().pending() = Self::Idle;
    }

    pub(super) fn set_destroy_waiting_for_commit(cached_state: &MultiCache) {
        *cached_state.get::<DecorationDestroyStateMachine>().pending() = Self::DestroyWaitingForCommit;
    }

    pub(super) fn is_destroy_waiting_for_commit(cached_state: &MultiCache) -> bool {
        *cached_state.get::<DecorationDestroyStateMachine>().pending() == Self::DestroyWaitingForCommit
    }

    pub(super) fn is_destroy_committed(cached_state: &MultiCache) -> bool {
        *cached_state.get::<DecorationDestroyStateMachine>().current() == Self::DestroyCommitted
    }
}

impl Cacheable for DecorationDestroyStateMachine {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        *self = match self {
            Self::Idle => Self::Idle,
            Self::DestroyWaitingForCommit => Self::DestroyCommitted,
            Self::DestroyCommitted => Self::Idle,
        };
        *self
    }
    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        *into = self;
    }
}
