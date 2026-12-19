// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Setting the cursor of a tool and the proximity mark

use super::*;

pub(crate) fn allow_setting_cursor<D>(
    handle: &TabletToolHandle<D>,
    serial: Serial,
    object_id: &ObjectId,
) -> bool
where
    D: TabletSeatHandler + 'static,
    <D as TabletSeatHandler>::ToolFocus: WaylandFocus,
{
    // Allow client if there is a tool grab for that client. Like drag and drop.
    if handle
        .grab_start_data()
        .and_then(|data| data.focus)
        .is_some_and(|focus| focus.0.same_client_as(object_id))
    {
        return true;
    }

    if !handle
        .arc
        .wp_tablet_tool
        .last_proximity_in
        .lock()
        .unwrap()
        .is_some_and(|last_serial| last_serial == serial)
    {
        return false; // Ignore mismatches in serial
    }

    // Only allow setting the cursor icon if the current tool focus is of the same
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

/// Records whether an instance of a tool was told that the tool is in proximity
pub(super) fn mark_in_proximity<D: TabletSeatHandler + 'static>(wp_tool: &ZwpTabletToolV2, told: bool) {
    if let Some(data) = wp_tool.data::<TabletToolUserData<D>>() {
        data.in_proximity.store(told, Ordering::Release);
        if !told {
            // the `proximity_out` that was just sent is closed by a `frame`, which comes later
            data.frame_owed.store(true, Ordering::Release);
        }
    }
}
