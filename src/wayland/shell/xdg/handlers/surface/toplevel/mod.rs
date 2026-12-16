// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::atomic::Ordering;

use crate::{
    utils::Serial,
    wayland::{
        Dispatch2, compositor,
        shell::{
            is_valid_parent,
            xdg::{ToplevelCachedState, XdgToplevelSurfaceData},
        },
    },
};

use wayland_protocols::xdg::{
    decoration::zv1::server::zxdg_toplevel_decoration_v1,
    shell::server::xdg_toplevel::{self, XdgToplevel},
};

use wayland_server::{DataInit, DisplayHandle, Resource, WEnum, backend::ClientId, protocol::wl_surface};

use crate::wayland::shell::xdg::handlers::surface::{
    SurfaceCachedState, ToplevelConfigure, XdgShellHandler, XdgShellSurfaceUserData, XdgSurfaceUserData,
    XdgToplevelSurfaceRoleAttributes,
};

mod dispatch;
mod functions;

pub use functions::*;
