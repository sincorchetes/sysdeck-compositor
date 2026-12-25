// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Graphic tablet related types for smithay's input abstraction
//!
//! This module provides some types loosely resembling instances of wayland tablet seat, tablet and
//! tablet tool. It is however not directly tied to wayland and can be used to multiplex various
//! tablet-related operations between different handlers.
//!
//! If the `wayland_frontend`-feature is enabled, the `sysdeck_compositor::wayland::tablet_manager`-module
//! provides additional functionality for the provided types of this module to map them to
//! advertised wayland globals and objects.
//!
//! ## How to use it
//!
//! To start using this module, you need to create a [`TabletSeat`] from an existing [`Seat`].
//! Additionally, you want to implement the [`TabletSeatHandler`] trait.
//!
//! ### Initialization
//!
//! ```
//! use sysdeck_compositor::input::{Seat, SeatState, SeatHandler, pointer::CursorImageStatus};
//! use sysdeck_compositor::input::tablet::{TabletSeatHandler, TabletSeatTrait};
//! use sysdeck_compositor::backend::input::TabletToolDescriptor;
//! # use sysdeck_compositor::backend::input::{InputTime, KeyState};
//! # use sysdeck_compositor::input::{
//! #   pointer::{PointerTarget, AxisFrame, MotionEvent, ButtonEvent, RelativeMotionEvent,
//! #             GestureSwipeBeginEvent, GestureSwipeUpdateEvent, GestureSwipeEndEvent,
//! #             GesturePinchBeginEvent, GesturePinchUpdateEvent, GesturePinchEndEvent,
//! #             GestureHoldBeginEvent, GestureHoldEndEvent},
//! #   keyboard::{KeyboardTarget, KeysymHandle, ModifiersState},
//! #   touch::{DownEvent, UpEvent, MotionEvent as TouchMotionEvent, ShapeEvent, OrientationEvent, TouchTarget, FrameMarker},
//! #   tablet::{Tablet, tool::{self, TabletToolTarget}},
//! # };
//! # use sysdeck_compositor::utils::{IsAlive, Serial};
//!
//! struct State {
//!     seat_state: SeatState<Self>,
//!     // ...
//! };
//!
//! let mut seat_state = SeatState::<State>::new();
//!
//! // create the seat
//! let seat = seat_state.new_seat(
//!     "seat-0",  // the name of the seat, will be advertized to clients
//! );
//! // create the associated tablet seat.
//! let tablet_seat = seat.tablet_seat();
//!
//! # #[derive(Debug, Clone, PartialEq)]
//! # struct Target;
//! # impl IsAlive for Target {
//! #   fn alive(&self) -> bool { true }
//! # }
//! # impl PointerTarget<State> for Target {
//! #   fn enter(&self, seat: &Seat<State>, data: &mut State, event: &MotionEvent) {}
//! #   fn motion(&self, seat: &Seat<State>, data: &mut State, event: &MotionEvent) {}
//! #   fn relative_motion(&self, seat: &Seat<State>, data: &mut State, event: &RelativeMotionEvent) {}
//! #   fn button(&self, seat: &Seat<State>, data: &mut State, event: &ButtonEvent) {}
//! #   fn axis(&self, seat: &Seat<State>, data: &mut State, frame: AxisFrame) {}
//! #   fn frame(&self, seat: &Seat<State>, data: &mut State) {}
//! #   fn leave(&self, seat: &Seat<State>, data: &mut State, serial: Serial, time: InputTime) {}
//! #   fn gesture_swipe_begin(&self, seat: &Seat<State>, data: &mut State, event: &GestureSwipeBeginEvent) {}
//! #   fn gesture_swipe_update(&self, seat: &Seat<State>, data: &mut State, event: &GestureSwipeUpdateEvent) {}
//! #   fn gesture_swipe_end(&self, seat: &Seat<State>, data: &mut State, event: &GestureSwipeEndEvent) {}
//! #   fn gesture_pinch_begin(&self, seat: &Seat<State>, data: &mut State, event: &GesturePinchBeginEvent) {}
//! #   fn gesture_pinch_update(&self, seat: &Seat<State>, data: &mut State, event: &GesturePinchUpdateEvent) {}
//! #   fn gesture_pinch_end(&self, seat: &Seat<State>, data: &mut State, event: &GesturePinchEndEvent) {}
//! #   fn gesture_hold_begin(&self, seat: &Seat<State>, data: &mut State, event: &GestureHoldBeginEvent) {}
//! #   fn gesture_hold_end(&self, seat: &Seat<State>, data: &mut State, event: &GestureHoldEndEvent) {}
//! # }
//! # impl KeyboardTarget<State> for Target {
//! #   fn enter(&self, seat: &Seat<State>, data: &mut State, keys: Vec<KeysymHandle<'_>>, serial: Serial) {}
//! #   fn leave(&self, seat: &Seat<State>, data: &mut State, serial: Serial) {}
//! #   fn key(
//! #       &self,
//! #       seat: &Seat<State>,
//! #       data: &mut State,
//! #       key: KeysymHandle<'_>,
//! #       state: KeyState,
//! #       serial: Serial,
//! #       time: InputTime,
//! #   ) {}
//! #   fn modifiers(&self, seat: &Seat<State>, data: &mut State, modifiers: ModifiersState, serial: Serial) {}
//! # }
//! # impl TouchTarget<State> for Target {
//! #   fn down(&self, seat: &Seat<State>, data: &mut State, event: &DownEvent) {}
//! #   fn up(&self, seat: &Seat<State>, data: &mut State, event: &UpEvent) {}
//! #   fn motion(&self, seat: &Seat<State>, data: &mut State, event: &TouchMotionEvent) {}
//! #   fn frame(&self, seat: &Seat<State>, data: &mut State, marker: FrameMarker) {}
//! #   fn cancel(&self, seat: &Seat<State>, data: &mut State, marker: FrameMarker) {}
//! #   fn shape(&self, seat: &Seat<State>, data: &mut State, event: &ShapeEvent) {}
//! #   fn orientation(&self, seat: &Seat<State>, data: &mut State, event: &OrientationEvent) {}
//! #   fn last_frame(&self, seat: &Seat<State>, data: &mut State) -> Option<FrameMarker> { unimplemented!() }
//! # }
//! # impl TabletToolTarget<State> for Target {
//! #   fn proximity_in(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor, tablet: &Tablet, serial: Serial) {}
//! #   fn proximity_out(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor) {}
//! #   fn down(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor, event: &tool::DownEvent) {}
//! #   fn up(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor, event: &tool::UpEvent) {}
//! #   fn motion(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor, event: &tool::MotionEvent) {}
//! #   fn axis(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor, frame: tool::AxisFrame) {}
//! #   fn button(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor, event: &tool::ButtonEvent) {}
//! #   fn frame(&self, seat: &Seat<State>, data: &mut State, tool_descriptor: &TabletToolDescriptor, time: InputTime) {}
//! # }
//!
//! // implement the required traits
//! impl SeatHandler for State {
//!     type KeyboardFocus = Target;
//!     type PointerFocus = Target;
//!     type TouchFocus = Target;
//!
//!     fn seat_state(&mut self) -> &mut SeatState<Self> {
//!         &mut self.seat_state
//!     }
//!
//!     fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&Target>) {
//!         // handle focus changes, if you need to ...
//!     }
//!     fn cursor_image(&mut self, seat: &Seat<Self>, image: CursorImageStatus) {
//!         // handle new images for the cursor ...
//!     }
//! }
//!
//! impl TabletSeatHandler for State {
//!     type ToolFocus = Target;
//!
//!     fn tablet_tool_image(&mut self, tool: &TabletToolDescriptor, image: CursorImageStatus) {
//!         // handle new image for the given tool.
//!     }
//! }
//! ```
//!
//! ### Run usage
//!
//! Once the tablet seat is initialized, you can add tablet and tools to it.
//!
//! Currently, pads are unsupported by this module.
//!
//! You can add tablet and tools via methods of the [`TabletSeat`] struct:
//! [`TabletSeat::add_tablet`] and [`TabletSeat::add_tool`].
//! These method return handles that can be cloned and sent across thread, so you can keep them
//! around in your event-handling code to forward inputs to your clients.
//!

use std::{
    collections::HashMap,
    fmt,
    hash::Hash,
    path::PathBuf,
    sync::{Arc, Mutex, Weak},
};

use crate::{
    backend::input::{Device, TabletToolDescriptor},
    input::{
        Seat, SeatHandler,
        pointer::CursorImageStatus,
        tablet::tool::{
            DownGrab, GrabStartData as TabletToolGrabStartData, TabletToolGrab, TabletToolHandle,
            TabletToolTarget,
        },
    },
};

#[cfg(feature = "wayland_frontend")]
use wayland_server::Weak as WlWeak;

pub mod tool;

/// Description of graphics tablet device
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct TabletDescriptor {
    /// Tablet device name
    pub name: String,
    /// Tablet device USB (product,vendor) id
    pub usb_id: Option<(u32, u32)>,
    /// Path to the device
    pub syspath: Option<PathBuf>,
}

impl<D: Device> From<&D> for TabletDescriptor {
    #[inline]
    fn from(device: &D) -> Self {
        TabletDescriptor {
            name: device.name(),
            syspath: device.syspath(),
            usb_id: device.usb_id(),
        }
    }
}

pub(crate) struct TabletRc {
    pub(crate) descriptor: TabletDescriptor,
    #[cfg(feature = "wayland_frontend")]
    pub(crate) wp_tablet: crate::wayland::tablet_manager::tablet::WpTabletHandle,
}

#[cfg(not(feature = "wayland_frontend"))]
impl fmt::Debug for TabletRc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TabletRc")
            .field("descriptor", &self.descriptor)
            .finish()
    }
}

#[cfg(feature = "wayland_frontend")]
impl fmt::Debug for TabletRc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TabletRc")
            .field("descriptor", &self.descriptor)
            .field("wp_tablet", &self.wp_tablet)
            .finish()
    }
}

/// Handle to a tablet device
///
/// Tablet represents one graphics tablet device
pub struct Tablet {
    pub(crate) arc: Arc<TabletRc>,
}

impl Tablet {
    pub(super) fn new(descriptor: TabletDescriptor) -> Self {
        Self {
            arc: Arc::new(TabletRc {
                descriptor,
                #[cfg(feature = "wayland_frontend")]
                wp_tablet: Default::default(),
            }),
        }
    }

    /// Get a descriptor for this tablet
    pub fn descriptor(&self) -> &TabletDescriptor {
        &self.arc.descriptor
    }
}

impl fmt::Debug for Tablet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tablet").field("arc", &self.arc).finish()
    }
}

impl Clone for Tablet {
    fn clone(&self) -> Self {
        Self {
            arc: self.arc.clone(),
        }
    }
}

impl PartialEq for Tablet {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.arc, &other.arc)
    }
}

impl Eq for Tablet {}

impl Hash for Tablet {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.arc).hash(state)
    }
}

mod seat_methods;
mod seat_trait;
mod tablet_seat;
#[cfg(all(test, feature = "wayland_frontend"))]
mod tests;
mod weak_tablet;

pub use seat_trait::*;
pub use tablet_seat::*;
pub use weak_tablet::*;
