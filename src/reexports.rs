// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Reexports of crates, that are part of the public api, for convenience

pub use calloop;
#[cfg(feature = "backend_drm")]
pub use drm;
#[cfg(feature = "backend_gbm")]
pub use gbm;
#[cfg(feature = "backend_libinput")]
pub use input;
pub use rustix;
#[cfg(feature = "backend_udev")]
pub use udev;
#[cfg(feature = "wayland_frontend")]
pub use wayland_protocols;
#[cfg(feature = "wayland_frontend")]
pub use wayland_protocols_misc;
#[cfg(feature = "wayland_frontend")]
pub use wayland_protocols_wlr;
#[cfg(feature = "wayland_frontend")]
pub use wayland_server;
#[cfg(feature = "backend_winit")]
pub use winit;
