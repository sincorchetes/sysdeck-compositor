// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! How deep a chain of popups may be, and whether a parent is valid for a popup

use super::*;

/// How many popups a walk up a chain of popups goes through before it takes the chain for a loop
///
/// Real chains are a handful of popups deep (menu, submenu, submenu).
pub const MAX_POPUP_CHAIN: usize = 256;

/// Whether `parent` can be the parent of the popup that is made of the surface `popup`
///
/// It cannot if it is that surface or if going up from it through popups reaches that surface,
/// because the popups would be each other's ancestors and a walk up the chain would never end.
pub(crate) fn is_valid_popup_parent(popup: &wl_surface::WlSurface, parent: &wl_surface::WlSurface) -> bool {
    let mut current = parent.clone();
    for _ in 0..MAX_POPUP_CHAIN {
        if current == *popup {
            return false;
        }
        let next = compositor::with_states(&current, |states| {
            if states.role != Some(XDG_POPUP_ROLE) {
                return None;
            }
            states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .and_then(|data| data.lock().unwrap().parent.clone())
        });
        match next {
            Some(next) => current = next,
            None => return true,
        }
    }
    false
}

#[cfg(test)]
mod popup_parent_tests {
    use super::*;
    use crate::wayland::test_support::TestServer;

    #[test]
    fn a_toplevel_is_a_valid_parent() {
        let server = TestServer::new();
        let (toplevel, popup) = (server.toplevel(), server.surface());

        assert!(is_valid_popup_parent(&popup, &toplevel));
    }

    #[test]
    fn a_popup_is_a_valid_parent_of_another_popup() {
        let server = TestServer::new();
        let toplevel = server.toplevel();
        let menu = server.popup(Some(&toplevel));
        let submenu = server.surface();

        assert!(is_valid_popup_parent(&submenu, &menu));
    }

    #[test]
    fn a_popup_cannot_be_its_own_parent() {
        let server = TestServer::new();
        let surface = server.surface();

        assert!(!is_valid_popup_parent(&surface, &surface));
    }

    #[test]
    fn a_popup_cannot_be_the_child_of_its_own_popup() {
        let server = TestServer::new();
        // `second` is made a popup of `first` before `first` is anything, which the protocol allows
        let first = server.surface();
        let second = server.popup(Some(&first));

        assert!(!is_valid_popup_parent(&first, &second));
    }

    #[test]
    fn a_chain_longer_than_any_real_one_is_refused() {
        let server = TestServer::new();
        let toplevel = server.toplevel();
        let mut last = toplevel;
        for _ in 0..MAX_POPUP_CHAIN + 1 {
            last = server.popup(Some(&last));
        }
        let next = server.surface();

        assert!(!is_valid_popup_parent(&next, &last));
    }
}
