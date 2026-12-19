// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use portable_atomic::AtomicF64;
use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_seat_v2::ZwpTabletSeatV2,
    zwp_tablet_tool_v2::{self, ZwpTabletToolV2},
};
use wayland_server::{
    Client, Dispatch, DisplayHandle, Resource, Weak,
    backend::{ClientId, ObjectId},
    protocol::wl_surface::WlSurface,
};

use crate::{
    backend::input::{ButtonState, InputTime, TabletToolCapabilities, TabletToolDescriptor, TabletToolType},
    input::{
        pointer::{CursorImageAttributes, CursorImageStatus},
        tablet::{
            Tablet, TabletSeat, TabletSeatHandler, TabletSeatTrait,
            tool::{
                self, AxisFrame, ButtonEvent, DownEvent, MotionEvent, TabletToolGrab, TabletToolHandle,
                TabletToolInternal, TabletToolRc, TabletToolTarget, UpEvent, WeakTabletToolHandle,
            },
        },
    },
    utils::{Client as ClientCoords, Clock, Monotonic, Point, Serial, iter::new_locked_obj_iter_from_vec},
    wayland::{
        Dispatch2,
        compositor::{self, CompositorHandler},
        seat::{CURSOR_IMAGE_ROLE, WaylandFocus},
    },
};

/// User data for ZwpTabletToolV2 object
#[derive(Debug)]
pub struct TabletToolUserData<D: TabletSeatHandler> {
    pub(crate) handle: WeakTabletToolHandle<D>,
    seat_id: ObjectId,
    client_scale: Arc<AtomicF64>,
    /// Whether this instance was sent `proximity_in` and not yet `proximity_out`: the events of
    /// a tool are only for the instances that were told it came.
    in_proximity: AtomicBool,
    /// Whether this instance was sent `proximity_out` and has not yet been sent the `frame` that
    /// ends that packet of events: the frame goes out although the instance is no longer in proximity.
    frame_owed: AtomicBool,
}

#[derive(Default, Debug)]
pub(crate) struct WpTabletToolHandle {
    pub(crate) bound: bool,
    pub(crate) last_proximity_in: Mutex<Option<Serial>>,
    pub(crate) last_down: Mutex<Option<Serial>>,
    known_instances: Mutex<Vec<Weak<ZwpTabletToolV2>>>,
}

mod conversions;
mod cursor;
mod dispatch;
mod seat_ext;
mod target;
mod wp_handle_events;
mod wp_handle_new;

pub(crate) use cursor::*;
