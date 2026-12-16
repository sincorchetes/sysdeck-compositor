// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The commit of a popup surface, and how its state is reached

use super::*;

impl PopupSurface {
    /// Handles the role specific commit error checking
    ///
    /// This should be called when the underlying WlSurface
    /// handles a wl_surface.commit request.
    pub(crate) fn pre_commit_hook<D: XdgShellHandler + 'static>(
        state: &mut D,
        _dh: &DisplayHandle,
        surface: &wl_surface::WlSurface,
    ) {
        let _span = trace_span!("xdg-popup pre-commit", surface = %surface.id()).entered();

        let res = compositor::with_states(surface, |states| {
            let mut role = states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();
            if role.parent.is_none() {
                return Err((
                    xdg_surface::Error::NotConstructed,
                    "xdg_popup must have parent before mapping",
                ));
            }

            let mut guard_popup = states.cached_state.get::<PopupCachedState>();
            let pending = guard_popup.pending();

            // The presence of last_acked always follows the buffer assignment because the
            // surface is not allowed to attach a buffer without acking the initial configure.
            let had_buffer_before = pending.last_acked.is_some();

            let grab = role.requested_grab.take();
            if grab.is_some() && had_buffer_before {
                let popups = &state.xdg_shell_state().known_popups;
                if let Some(popup) = popups.iter().find(|handle| handle.wl_surface == *surface) {
                    popup
                        .shell_surface
                        .post_error(xdg_popup::Error::InvalidGrab, "tried to grab after being mapped");
                } else {
                    error!("surface missing from known popups");
                }
                return Ok(None);
            }

            let mut guard_surface = states.cached_state.get::<SurfaceAttributes>();
            let has_buffer = match &guard_surface.pending().buffer {
                Some(BufferAssignment::NewBuffer(_)) => true,
                Some(BufferAssignment::Removed) => false,
                None => had_buffer_before,
            };
            // Need to check had_buffer_before in case the client attaches a null buffer for the
            // initial commit---we don't want to consider that as "got unmapped" and reset role.
            let got_unmapped = had_buffer_before && !has_buffer;

            if has_buffer {
                let Some(last_acked) = role.last_acked else {
                    return Err((
                        xdg_surface::Error::UnconfiguredBuffer,
                        "must ack the initial configure before attaching buffer",
                    ));
                };

                // The surface remains, or became mapped, track the last acked state.
                pending.last_acked = Some(last_acked);
            } else {
                // The surface remains, or became, unmapped, meaning that it's in the initial
                // configure stage.
                pending.last_acked = None;
            }

            if got_unmapped {
                trace!(
                    "got unmapped; resetting role and cached state; have {} pending configures",
                    role.pending_configures.len()
                );

                // All attributes are discarded when an xdg_surface is unmapped. Though, we keep
                // the list of pending configures because there's no way for a surface to tell
                // an in-flight configure apart from our next initial configure after unmapping.
                //
                // The parent and the positioner are what `get_popup` was made with, not a
                // state of the popup: the next initial commit needs them or the client is killed.
                let kept_parent = role.parent.take();
                let kept_state = role.current_server_state();
                let pending_configures = std::mem::take(&mut role.pending_configures);
                *role = Default::default();
                role.pending_configures = pending_configures;
                role.parent = kept_parent;
                role.server_pending = Some(kept_state);
                *guard_popup.pending() = Default::default();
            }

            Ok(grab)
        });

        match res {
            Ok(Some((seat, serial))) => {
                let popups = &state.xdg_shell_state().known_popups;
                if let Some(popup) = popups.iter().find(|handle| handle.wl_surface == *surface) {
                    let popup = popup.clone();
                    XdgShellHandler::grab(state, popup, seat, serial);
                } else {
                    error!("surface missing from known popups");
                }
            }
            Ok(None) => (),
            Err((error, msg)) => {
                let popups = &state.xdg_shell_state().known_popups;
                if let Some(popup) = popups.iter().find(|handle| handle.wl_surface == *surface) {
                    let data = popup
                        .shell_surface
                        .data::<self::handlers::XdgShellSurfaceUserData>()
                        .unwrap();
                    data.xdg_surface.post_error(error, msg);
                } else {
                    error!("surface missing from known popups");
                }
            }
        }
    }

    /// Send a `popup_done` event to the popup surface
    ///
    /// It means that the use has dismissed the popup surface, or that
    /// the pointer has left the area of popup grab if there was a grab.
    pub fn send_popup_done(&self) {
        self.shell_surface.popup_done();
    }

    /// Access the underlying `wl_surface` of this popup surface
    #[inline]
    pub fn wl_surface(&self) -> &wl_surface::WlSurface {
        &self.wl_surface
    }

    /// Access the underlying `xdg_popup` of this popup surface
    pub fn xdg_popup(&self) -> &xdg_popup::XdgPopup {
        &self.shell_surface
    }

    /// Allows the pending state of this popup to
    /// be manipulated.
    ///
    /// This should be used to inform the client about size and position changes,
    /// for example after a move of the parent toplevel.
    ///
    /// The state will be sent to the client when calling [`send_configure`](#method.send_configure).
    pub fn with_pending_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(&mut PopupState) -> T,
    {
        compositor::with_states(&self.wl_surface, |states| {
            let mut attributes = states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();
            if attributes.server_pending.is_none() {
                attributes.server_pending = Some(attributes.current_server_state());
            }

            let server_pending = attributes.server_pending.as_mut().unwrap();
            f(server_pending)
        })
    }

    /// Tests this [`PopupSurface`] for pending changes
    ///
    /// Returns `true` if [`with_pending_state`](PopupSurface::with_pending_state) was used to manipulate the state
    /// and resulted in a different state or if the initial configure is still pending.
    pub fn has_pending_changes(&self) -> bool {
        compositor::with_states(&self.wl_surface, |states| {
            let attributes = states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();

            !attributes.initial_configure_sent || attributes.has_pending_changes()
        })
    }

    /// Provides access to the current committed cached state.
    pub fn with_cached_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(&PopupCachedState) -> T,
    {
        compositor::with_states(&self.wl_surface, |states| {
            let mut guard = states.cached_state.get::<PopupCachedState>();
            f(guard.current())
        })
    }

    /// Provides access to the current committed state.
    ///
    /// This is the state that the client last acked before making the current commit.
    pub fn with_committed_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(Option<&PopupState>) -> T,
    {
        self.with_cached_state(move |state| f(state.last_acked.as_ref().map(|c| &c.state)))
    }
}

#[cfg(test)]
mod popup_unmap_tests {
    use super::*;
    use crate::wayland::compositor::{BufferAssignment, SurfaceAttributes};
    use crate::wayland::test_support::TestServer;

    fn positioner() -> PositionerState {
        PositionerState {
            rect_size: (30, 20).into(),
            anchor_rect: Rectangle::new((5, 5).into(), (10, 10).into()),
            ..Default::default()
        }
    }

    /// A popup the client has mapped, then commits with no buffer
    fn unmapped_popup(server: &TestServer, parent: &wl_surface::WlSurface) -> wl_surface::WlSurface {
        let popup = server.popup(Some(parent));
        let configure = PopupConfigure {
            state: PopupState {
                geometry: positioner().get_geometry(),
                positioner: positioner(),
            },
            serial: Serial::from(1),
            reposition_token: None,
        };
        compositor::with_states(&popup, |states| {
            let mut role = states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();
            role.last_acked = Some(configure);
            states.cached_state.get::<PopupCachedState>().pending().last_acked = Some(configure);
            states.cached_state.get::<SurfaceAttributes>().pending().buffer = Some(BufferAssignment::Removed);
        });
        popup
    }

    #[test]
    fn a_popup_that_unmaps_keeps_its_parent_and_its_positioner() {
        let mut server = TestServer::new();
        let parent = server.toplevel();
        let popup = unmapped_popup(&server, &parent);
        let dh = server.handle();

        PopupSurface::pre_commit_hook(&mut server.state, &dh, &popup);

        compositor::with_states(&popup, |states| {
            let role = states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();
            assert_eq!(role.parent.as_ref(), Some(&parent));
            let state = role
                .server_pending
                .expect("the next initial configure has a state");
            assert_eq!(state.positioner, positioner());
            assert_eq!(state.geometry, positioner().get_geometry());
            assert!(role.last_acked.is_none());
        });
    }
}
