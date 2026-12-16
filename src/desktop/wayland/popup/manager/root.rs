// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Finding the root surface and the coordinates of a popup

use super::*;

/// Finds the toplevel wl_surface this popup belongs to.
///
/// Either because the parent of this popup is said toplevel
/// or because its parent popup belongs (indirectly) to said toplevel.
pub fn find_popup_root_surface(popup: &PopupKind) -> Result<WlSurface, DeadResource> {
    root_surface_of(popup.parent().ok_or(DeadResource)?)
}

/// The surface at the top of a chain of popups that starts at `parent`
///
/// A chain that does not end within [`MAX_POPUP_CHAIN`] steps is a loop (a client can build one with
/// requests that were not refused in the past) and is reported like a popup without a parent.
pub(super) fn root_surface_of(mut parent: WlSurface) -> Result<WlSurface, DeadResource> {
    for _ in 0..MAX_POPUP_CHAIN {
        if get_role(&parent) != Some(XDG_POPUP_ROLE) {
            return Ok(parent);
        }
        parent = with_states(&parent, |states| {
            states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .and_then(|data| data.lock().unwrap().parent.as_ref().cloned())
        })
        .ok_or(DeadResource)?;
    }
    Err(DeadResource)
}

/// Computes this popup's location relative to its toplevel wl_surface's geometry.
///
/// This function will go up the parent stack and add up the relative locations. Useful for
/// transitive children popups.
pub fn get_popup_toplevel_coords(popup: &PopupKind) -> Point<i32, Logical> {
    let mut parent = match popup.parent() {
        Some(parent) => parent,
        None => return (0, 0).into(),
    };

    let mut offset = (0, 0).into();
    for _ in 0..MAX_POPUP_CHAIN {
        if get_role(&parent) != Some(XDG_POPUP_ROLE) {
            break;
        }
        offset += with_states(&parent, |states| {
            states
                .cached_state
                .get::<PopupCachedState>()
                .current()
                .last_acked
                .map(|c| c.state.geometry.loc)
                .unwrap_or_default()
        });
        let next = with_states(&parent, |states| {
            states
                .data_map
                .get::<Mutex<XdgPopupSurfaceRoleAttributes>>()
                .and_then(|data| data.lock().unwrap().parent.as_ref().cloned())
        });
        match next {
            Some(next) => parent = next,
            // A popup that lost its parent (it was unmapped) ends the chain
            None => break,
        }
    }

    offset
}
