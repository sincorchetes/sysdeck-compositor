// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Whether a client may set the cursor of a pointer

use super::*;

pub(crate) fn allow_setting_cursor<D>(handle: &PointerHandle<D>, serial: Serial, object_id: &ObjectId) -> bool
where
    D: SeatHandler + 'static,
    <D as SeatHandler>::PointerFocus: WaylandFocus,
{
    // Allow client if there is a pointer grab for that client. Like drag and drop.
    if handle
        .grab_start_data()
        .and_then(|data| data.focus)
        .is_some_and(|focus| focus.0.same_client_as(object_id))
    {
        return true;
    }

    if !handle
        .arc
        .wl_pointer
        .last_enter
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|last_serial| *last_serial == serial)
    {
        return false; // Ignore mismatches in serial
    }

    // Only allow setting the cursor icon if the current pointer focus is of the same
    // client.
    handle
        .arc
        .inner
        .lock()
        .unwrap()
        .focus
        .as_ref()
        .is_some_and(|(focus, _)| focus.same_client_as(object_id))
}
