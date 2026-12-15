// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The commit of a toplevel surface, and how its state is reached

use super::*;

impl ToplevelSurface {
    /// Handles the role specific commit error checking
    ///
    /// This should be called when the underlying WlSurface
    /// handles a wl_surface.commit request.
    pub(crate) fn pre_commit_hook<D: XdgShellHandler + 'static>(
        state: &mut D,
        _dh: &DisplayHandle,
        surface: &wl_surface::WlSurface,
    ) {
        let _span = trace_span!("xdg-toplevel pre-commit", surface = %surface.id()).entered();

        // Set when the toplevel unmaps: what its children are given as their parent
        let mut unmapped_from: Option<Option<wl_surface::WlSurface>> = None;

        let error = compositor::with_states(surface, |states| {
            let mut role = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();

            let mut guard_toplevel = states.cached_state.get::<ToplevelCachedState>();
            let pending = guard_toplevel.pending();

            // The presence of last_acked always follows the buffer assignment because the
            // surface is not allowed to attach a buffer without acking the initial configure.
            let had_buffer_before = pending.last_acked.is_some();

            let mut guard_surface = states.cached_state.get::<SurfaceAttributes>();
            let has_buffer = match &guard_surface.pending().buffer {
                Some(BufferAssignment::NewBuffer(_)) => true,
                Some(BufferAssignment::Removed) => false,
                None => had_buffer_before,
            };
            // Need to check had_buffer_before in case the client attaches a null buffer for the
            // initial commit---we don't want to consider that as "got unmapped" and reset role.
            let got_unmapped = had_buffer_before && !has_buffer;

            decoration::xdg_toplevel_pre_commit_hook(&states.cached_state, &mut role);

            if has_buffer {
                let Some(last_acked) = role.last_acked.clone() else {
                    return Some((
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
                // This can be reproduced with wleird-unmap if, say, and Activated configure is
                // timed right.
                unmapped_from = Some(role.parent.clone());
                let pending_configures = std::mem::take(&mut role.pending_configures);
                *role = Default::default();
                role.pending_configures = pending_configures;
                *guard_toplevel.pending() = Default::default();

                // Don't forget to prepare the default capabilities though.
                let default_capabilities = &state.xdg_shell_state().default_capabilities;
                role.server_pending = Some(Default::default());
                let current_capabilities = &mut role.server_pending.as_mut().unwrap().capabilities;
                current_capabilities.replace(default_capabilities.capabilities.iter().copied());
            }

            None
        });

        if let Some((error, msg)) = error {
            // The surface attached a buffer without acking the initial configure.
            let toplevels = &state.xdg_shell_state().known_toplevels;
            if let Some(toplevel) = toplevels.iter().find(|handle| handle.wl_surface == *surface) {
                let data = toplevel
                    .shell_surface
                    .data::<self::handlers::XdgShellSurfaceUserData>()
                    .unwrap();
                data.xdg_surface.post_error(error, msg);
            } else {
                error!("surface missing from known toplevels");
            }
        }

        if let Some(new_parent) = unmapped_from {
            let toplevels: Vec<ToplevelSurface> = state
                .xdg_shell_state()
                .known_toplevels
                .iter()
                .filter(|toplevel| toplevel.alive())
                .cloned()
                .collect();
            let surfaces: Vec<_> = toplevels
                .iter()
                .map(|toplevel| toplevel.wl_surface().clone())
                .collect();
            let changed = reparent::reparent_children(&surfaces, surface, new_parent.as_ref());
            for toplevel in toplevels
                .into_iter()
                .filter(|toplevel| changed.contains(toplevel.wl_surface()))
            {
                XdgShellHandler::parent_changed(state, toplevel);
            }
        }
    }

    /// Send a "close" event to the client
    pub fn send_close(&self) {
        self.shell_surface.close()
    }

    /// Access the underlying `wl_surface` of this toplevel surface
    #[inline]
    pub fn wl_surface(&self) -> &wl_surface::WlSurface {
        &self.wl_surface
    }

    /// Access the underlying `xdg_toplevel` of this toplevel surface
    pub fn xdg_toplevel(&self) -> &xdg_toplevel::XdgToplevel {
        &self.shell_surface
    }

    /// Allows the pending state of this toplevel to
    /// be manipulated.
    ///
    /// This should be used to inform the client about size and state changes,
    /// for example after a resize request from the client.
    ///
    /// The state will be sent to the client when calling [`send_configure`](#method.send_configure).
    pub fn with_pending_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(&mut ToplevelState) -> T,
    {
        compositor::with_states(&self.wl_surface, |states| {
            let mut attributes = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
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

    /// Tests this [`ToplevelSurface`] for pending changes
    ///
    /// Returns `true` if [`with_pending_state`](ToplevelSurface::with_pending_state) was used to manipulate the state
    /// and resulted in a different state or if the initial configure is still pending.
    pub fn has_pending_changes(&self) -> bool {
        compositor::with_states(&self.wl_surface, |states| {
            let attributes = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();

            !attributes.initial_configure_sent || attributes.has_pending_changes()
        })
    }

    /// Provides access to the current committed cached state.
    pub fn with_cached_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(&ToplevelCachedState) -> T,
    {
        compositor::with_states(&self.wl_surface, |states| {
            let mut guard = states.cached_state.get::<ToplevelCachedState>();
            f(guard.current())
        })
    }

    /// Provides access to the current committed state.
    ///
    /// This is the state that the client last acked before making the current commit.
    pub fn with_committed_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(Option<&ToplevelState>) -> T,
    {
        self.with_cached_state(move |state| f(state.last_acked.as_ref().map(|c| &c.state)))
    }

    /// Returns the parent of this toplevel surface.
    pub fn parent(&self) -> Option<wl_surface::WlSurface> {
        handlers::get_parent(&self.shell_surface)
    }
}
