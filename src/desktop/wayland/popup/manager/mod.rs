// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use crate::{
    input::{Seat, SeatHandler},
    utils::{DeadResource, IsAlive, Logical, Point, Serial},
    wayland::{
        compositor::{get_role, with_states},
        seat::WaylandFocus,
        shell::xdg::{
            MAX_POPUP_CHAIN, PopupCachedState, XDG_POPUP_ROLE, XdgPopupSurfaceData,
            XdgPopupSurfaceRoleAttributes,
        },
    },
};
use std::sync::{Arc, Mutex};
use tracing::trace;
use wayland_protocols::xdg::shell::server::xdg_wm_base;
use wayland_server::{Resource, protocol::wl_surface::WlSurface};

use super::{PopupGrab, PopupGrabError, PopupGrabInner, PopupKind};

mod popup_manager;
mod root;
#[cfg(test)]
mod tests;
mod tree;

pub use popup_manager::*;
pub use root::*;
use tree::*;
