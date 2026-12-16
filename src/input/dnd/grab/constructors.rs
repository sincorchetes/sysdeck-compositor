// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Starting a grab from a pointer or from a touch point

use super::*;

impl<D: SeatHandler, S: Source> DnDGrab<D, S, D::PointerFocus>
where
    D::PointerFocus: DndFocus<D>,
{
    /// Create a new DnDGrab from an implicit pointer grab for a given source
    pub fn new_pointer(
        #[cfg(feature = "wayland_frontend")] dh: &DisplayHandle,
        start_data: PointerGrabStartData<D>,
        source: S,
        seat: Seat<D>,
    ) -> Self {
        let last_position = start_data.location;
        Self {
            #[cfg(feature = "wayland_frontend")]
            dh: dh.clone(),
            pointer_start_data: Some(start_data),
            touch_start_data: None,
            last_position,
            data_source: Arc::new(source),
            current_focus: None,
            offer_data: None,
            seat,
            should_drop: false,
        }
    }
}

impl<D: SeatHandler, S: Source> DnDGrab<D, S, D::TouchFocus>
where
    D::TouchFocus: DndFocus<D>,
{
    /// Create a new DnDGrab from an implicit touch grab for a given source
    pub fn new_touch(
        #[cfg(feature = "wayland_frontend")] dh: &DisplayHandle,
        start_data: TouchGrabStartData<D>,
        source: S,
        seat: Seat<D>,
    ) -> Self {
        let last_position = start_data.location;
        Self {
            #[cfg(feature = "wayland_frontend")]
            dh: dh.clone(),
            pointer_start_data: None,
            touch_start_data: Some(start_data),
            last_position,
            data_source: Arc::new(source),
            current_focus: None,
            offer_data: None,
            seat,
            should_drop: false,
        }
    }
}
