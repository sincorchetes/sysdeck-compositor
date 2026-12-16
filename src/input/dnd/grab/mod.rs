// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::{fmt, sync::Arc};

#[cfg(feature = "wayland_frontend")]
use wayland_server::DisplayHandle;

use crate::{
    backend::input::InputTime,
    input::{
        Seat, SeatHandler,
        dnd::OfferData,
        pointer::{
            AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
            GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent,
            GestureSwipeUpdateEvent, GrabStartData as PointerGrabStartData,
            MotionEvent as PointerMotionEvent, PointerGrab, PointerInnerHandle, RelativeMotionEvent,
        },
        touch::{
            DownEvent, GrabStartData as TouchGrabStartData, MotionEvent as TouchMotionEvent, TouchGrab,
            TouchInnerHandle, UpEvent,
        },
    },
    utils::{Logical, Point, SERIAL_COUNTER, Serial},
};

use super::{DndFocus, Source};

mod constructors;
mod grab_impl;
mod pointer_grab;
mod target;
mod touch_grab;
mod types;

pub use target::*;
pub use types::*;
