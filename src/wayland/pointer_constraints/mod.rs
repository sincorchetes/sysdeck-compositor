// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Protocol for confining the pointer.
//!
//! This provides a way for the client to request that the pointer is confined to a region or
//! locked in place.
use std::{
    collections::{HashMap, hash_map},
    ops,
    sync::{
        Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
};

use wayland_protocols::wp::pointer_constraints::zv1::server::{
    zwp_confined_pointer_v1::{self, ZwpConfinedPointerV1},
    zwp_locked_pointer_v1::{self, ZwpLockedPointerV1},
    zwp_pointer_constraints_v1::{self, Lifetime, ZwpPointerConstraintsV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum,
    backend::{GlobalId, ObjectId},
    protocol::{wl_region::WlRegion, wl_surface::WlSurface},
};

use super::compositor::{self, RegionAttributes};
use crate::{
    input::{
        SeatHandler,
        pointer::{PointerHandle, PointerRc},
    },
    utils::{Logical, Point},
    wayland::{Dispatch2, GlobalData, GlobalDispatch2, seat::PointerUserData},
};

const VERSION: u32 = 1;

mod constraint;
mod dispatch_manager;
mod dispatch_pointer;
mod handler;
mod internal;
mod state;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wire_tests;

pub use constraint::*;
pub use handler::*;
use internal::*;
pub use state::*;
