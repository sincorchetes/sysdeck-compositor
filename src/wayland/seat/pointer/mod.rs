// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::{Arc, Mutex, atomic::Ordering};

use portable_atomic::AtomicF64;
use wayland_server::{
    Client, DisplayHandle, Resource, Weak,
    backend::{ClientId, ObjectId},
    protocol::{
        wl_pointer::{
            self, Axis as WlAxis, AxisSource as WlAxisSource, ButtonState as WlButtonState, Request,
            WlPointer,
        },
        wl_surface::WlSurface,
    },
};

use crate::{
    backend::input::{Axis, AxisSource, ButtonState, InputTime},
    input::{
        Seat,
        pointer::{
            AxisFrame, ButtonEvent, CursorImageAttributes, CursorImageStatus, GestureHoldBeginEvent,
            GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent,
            GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent, MotionEvent,
            PointerHandle, PointerRc, PointerTarget, RelativeMotionEvent,
        },
    },
    utils::{Client as ClientCoords, Point, Serial, iter::new_locked_obj_iter_from_vec},
    wayland::{
        Dispatch2, compositor,
        pointer_constraints::{ConstraintRemove, PointerConstraintsHandler, with_pointer_constraint},
    },
};

use super::{SeatHandler, WaylandFocus};

// Use to accumulate discrete values for `wl_pointer` < 8
#[derive(Default)]
struct V120UserData {
    x: i32,
    y: i32,
}

/// WlSurface role of a cursor image icon
pub const CURSOR_IMAGE_ROLE: &str = "cursor_image";

mod conversions;
mod cursor;
mod dispatch;
mod pointer_handle;
mod target;
mod wl_handle;

pub(crate) use cursor::*;
pub use dispatch::*;
pub(crate) use wl_handle::*;
