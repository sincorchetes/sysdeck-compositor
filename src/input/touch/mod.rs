// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Touch-related types for smithay's input abstraction

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use tracing::{info_span, instrument};
#[cfg(feature = "wayland_frontend")]
use wayland_server::Weak;

use crate::backend::input::{InputTime, TouchSlot};
use crate::input::{Grab, GrabOp};
use crate::utils::{IsAlive, Logical, Point, Serial};

pub use grab::{DefaultGrab, GrabStartData, TouchDownGrab, TouchGrab};

use super::{Seat, SeatHandler};

mod grab;

crate::utils::ids::id_gen!(frame_marker);

/// A marker to identify a given touch frame.
///
/// This marker is sent to [`TouchTarget`] during `frame` and `cancel`, and can be returned via the
/// [`TouchTarget::last_frame`] function. They are used internally by [`TouchHandle`] to avoid
/// sending `frame` and `cancel` event more than once.
///
/// FrameMarker are used instead of comparing [`TouchTarget`] as different [`TouchTarget`] could
/// refer to the same underlying object (e.g. multiple surfaces belonging to the same wayland
/// `Client`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameMarker(usize);

mod events;
mod handle;
mod handle_events;
mod handle_grab;
#[cfg(all(test, feature = "wayland_frontend"))]
mod handle_tests;
mod inner_handle;
mod internal;

pub use events::*;
pub use handle::*;
pub use inner_handle::*;
pub(crate) use internal::*;
