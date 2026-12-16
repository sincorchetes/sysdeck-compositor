// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tablet Tool related types for smithay's input abstraction

use core::fmt;
use std::sync::{Arc, Mutex};
use std::{hash::Hash, sync::Weak};

use crate::{
    backend::input::{ButtonState, InputTime, TabletToolDescriptor},
    input::{
        Grab, GrabOp, Seat, SeatHandler,
        pointer::Focus,
        tablet::{Tablet, TabletSeat, TabletSeatHandler},
    },
    utils::{IsAlive, Logical, Point, Serial},
};

pub(crate) mod grab;
pub use grab::{DefaultGrab, DownGrab, GrabStartData, GrabTrigger, TabletToolGrab};

mod events;
mod handle;
mod handle_events;
mod handle_grab;
mod inner_handle;
mod internal;
mod internal_events;
mod rc;
mod target;
#[cfg(all(test, feature = "wayland_frontend"))]
mod tests;

pub use events::*;
pub use handle::*;
pub use inner_handle::*;
pub(crate) use internal::*;
pub(crate) use rc::*;
pub use target::*;
