// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the small utilities: serials, clocks, ids, hooks, file descriptors and the like

mod alive_tracker;
mod clock;
mod fd;
#[cfg(feature = "wayland_frontend")]
mod hook;
#[cfg(feature = "wayland_frontend")]
mod iter;
mod sealed_file;
mod serial;
