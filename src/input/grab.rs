// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The grab that a seat device holds

use super::*;

pub(crate) struct Grab<G: ?Sized> {
    pub(super) serial: Serial,
    pub(super) handler: Box<G>,
}

impl<G: ?Sized> fmt::Debug for Grab<G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Grab")
            .field("serial", &self.serial)
            .finish_non_exhaustive()
    }
}

pub(super) enum GrabOp<G: ?Sized> {
    Keep,
    Unset,
    Set(Serial, Box<G>),
}

impl<G: ?Sized> GrabOp<G> {
    pub(super) fn apply(self, grab: &mut Option<Grab<G>>) {
        match self {
            GrabOp::Keep => {}
            GrabOp::Unset => {
                *grab = None;
            }
            GrabOp::Set(serial, handler) => {
                *grab = Some(Grab { serial, handler });
            }
        }
    }
}
