// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use wayland_server::{
    DataInit, Dispatch, DisplayHandle, New, Resource, WEnum,
    protocol::{
        wl_callback::{self, WlCallback},
        wl_compositor::{self, WlCompositor},
        wl_region::{self, WlRegion},
        wl_subcompositor::{self, WlSubcompositor},
        wl_subsurface::{self, WlSubsurface},
        wl_surface::{self, WlSurface},
    },
};

use crate::utils::{
    Client, Logical, Point,
    alive_tracker::{AliveTracker, IsAlive},
};

use crate::wayland::{Dispatch2, GlobalData, GlobalDispatch2};

use super::{
    BufferAssignment, CompositorHandler, Damage, Rectangle, RectangleKind, RegionAttributes,
    SurfaceAttributes,
    cache::Cacheable,
    tree::{Location, PrivateSurfaceData, SetParentError},
};

use tracing::trace;

/// User data for WlSurface
#[derive(Debug)]
pub struct SurfaceUserData {
    pub(crate) inner: Mutex<PrivateSurfaceData>,
    alive_tracker: AliveTracker,
    pub(super) user_state_type: (std::any::TypeId, &'static str),
}

mod compositor_global;
mod dispatch_subsurface;
mod dispatch_surface;
mod pending_cap;
mod region;
mod subcompositor;
mod subsurface;
mod surface_data;

pub use region::*;
pub use subsurface::*;
