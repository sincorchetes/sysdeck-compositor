// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

#[cfg(feature = "wayland_frontend")]
use crate::utils::Serial;
use crate::{
    desktop::{PopupManager, space::RenderZindex, utils::*},
    output::Output,
    utils::{IsAlive, Logical, Point, Rectangle, user_data::UserDataMap},
    wayland::{
        compositor::{SurfaceData, with_states},
        dmabuf::DmabufFeedback,
        seat::WaylandFocus,
        shell::xdg::{SurfaceCachedState, ToplevelSurface},
    },
};
use std::{
    borrow::Cow,
    hash::{Hash, Hasher},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};
use wayland_protocols::{
    wp::presentation_time::server::wp_presentation_feedback, xdg::shell::server::xdg_toplevel,
};
use wayland_server::protocol::wl_surface;

crate::utils::ids::id_gen!(window_id);

mod types;
mod weak_window;
mod window_impl;
mod window_requests;
#[cfg(all(test, feature = "wayland_frontend"))]
pub(in crate::desktop) mod wire_tests;

pub use types::*;
pub use weak_window::*;
