// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The helpers of the surface trees, on the windows and subsurfaces a client makes

use wayland_server::protocol::wl_surface::WlSurface;

use super::{super::window::wire_tests::Windowed, *};

mod presentation;
mod scanout;
mod throttling;
mod trees;

pub(super) fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

pub(super) fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A window of 16 by 16 pixels and its `wl_surface`
pub(super) fn shown() -> (Windowed, WlSurface) {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let surface = windowed.surface();
    (windowed, surface)
}
