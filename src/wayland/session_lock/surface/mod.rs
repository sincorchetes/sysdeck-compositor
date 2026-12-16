// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! ext-session-lock surface.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::backend::renderer::buffer_dimensions;
use crate::output::WeakOutput;
use crate::utils::{IsAlive, Logical, SERIAL_COUNTER, Serial, Size};
use crate::wayland::compositor::{self, BufferAssignment, Cacheable, SurfaceAttributes};
use crate::wayland::viewporter::{ViewportCachedState, ViewporterSurfaceState};
use _session_lock::ext_session_lock_surface_v1::{Error, ExtSessionLockSurfaceV1, Request};
use tracing::trace_span;
use wayland_protocols::ext::session_lock::v1::server::ext_session_lock_v1::ExtSessionLockV1;
use wayland_protocols::ext::session_lock::v1::server::{self as _session_lock, ext_session_lock_surface_v1};
use wayland_server::protocol::wl_surface::WlSurface;
use wayland_server::{Client, DataInit, DisplayHandle, Resource, Weak};

use crate::wayland::Dispatch2;
use crate::wayland::session_lock::SessionLockHandler;

/// User data for ext-session-lock surfaces.
#[derive(Debug)]
pub struct ExtLockSurfaceUserData {
    // `LockSurfaceAttributes` stored in the surface `data_map` contains a
    // `ExtSessionLockSurfaceV1`. So this reference needs to be weak to avoid a
    // cycle.
    pub(crate) surface: Weak<WlSurface>,
    pub(super) done: Arc<AtomicBool>,
    pub(super) output: Option<WeakOutput>,
    pub(super) locked_outputs: Arc<Mutex<Vec<WeakOutput>>>,
}

mod surface_attributes;
mod surface_dispatch;
mod surface_handle;
mod surface_state;

pub use surface_attributes::*;
pub use surface_handle::*;
pub use surface_state::*;
