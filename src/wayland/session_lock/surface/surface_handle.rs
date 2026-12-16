// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The lock surface handle.

use super::*;

/// Handle for a ext-session-lock surface.
#[derive(Clone, Debug)]
pub struct LockSurface {
    pub(super) lock: ExtSessionLockV1,
    pub(super) shell_surface: ExtSessionLockSurfaceV1,
    pub(super) surface: WlSurface,
}

impl PartialEq for LockSurface {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.surface == other.surface
    }
}

impl LockSurface {
    pub(crate) fn new(
        lock: ExtSessionLockV1,
        surface: WlSurface,
        shell_surface: ExtSessionLockSurfaceV1,
    ) -> Self {
        Self {
            lock,
            surface,
            shell_surface,
        }
    }

    /// Check if the surface is still alive.
    #[inline]
    pub fn alive(&self) -> bool {
        self.surface.alive()
    }

    /// Returns the lock instance this surface is associated with.
    pub fn ext_session_lock(&self) -> &ExtSessionLockV1 {
        &self.lock
    }

    /// Get the current pending configure state.
    pub fn get_pending_state(&self, attributes: &mut LockSurfaceAttributes) -> Option<LockSurfaceState> {
        let server_pending = attributes.server_pending.take()?;

        // Check if last state matches pending state.
        match attributes.current_server_state() {
            Some(state) if state == &server_pending => None,
            _ => Some(server_pending),
        }
    }

    /// Send a configure to the surface.
    ///
    /// You can manipulate the client's state using
    /// [`LockSurface::with_pending_state`].
    pub fn send_configure(&self) {
        compositor::with_states(&self.surface, |states| {
            // Get surface attributes.
            let attributes = states.data_map.get::<Mutex<LockSurfaceAttributes>>();
            let mut attributes = attributes.unwrap().lock().unwrap();

            // Create our new configure event.
            let pending = match self.get_pending_state(&mut attributes) {
                Some(pending) => pending,
                None => return,
            };
            let configure = LockSurfaceConfigure::new(pending);

            // Extract client configure state.
            let (width, height) = configure.state.size.unwrap_or_default().into();
            let serial = configure.serial;

            // Update pending state.
            attributes.pending_configures.push(configure);

            // Send configure to the client.
            self.shell_surface.configure(serial.into(), width, height);
        })
    }

    /// Access the underlying [`WlSurface`].
    #[inline]
    pub fn wl_surface(&self) -> &WlSurface {
        &self.surface
    }

    /// Manipulate this surface's pending state.
    pub fn with_pending_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(&mut LockSurfaceState) -> T,
    {
        compositor::with_states(&self.surface, |states| {
            let attributes = states.data_map.get::<Mutex<LockSurfaceAttributes>>();
            let mut attributes = attributes.unwrap().lock().unwrap();

            // Ensure pending state is initialized.
            if attributes.server_pending.is_none() {
                attributes.server_pending =
                    Some(attributes.current_server_state().cloned().unwrap_or_default());
            }

            let server_pending = attributes.server_pending.as_mut().unwrap();
            f(server_pending)
        })
    }

    /// Provides access to the current committed cached state.
    pub fn with_cached_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(&LockSurfaceCachedState) -> T,
    {
        compositor::with_states(&self.surface, |states| {
            let mut guard = states.cached_state.get::<LockSurfaceCachedState>();
            f(guard.current())
        })
    }

    /// Provides access to the current committed state.
    ///
    /// This is the state that the client last acked before making the current commit.
    pub fn with_committed_state<F, T>(&self, f: F) -> T
    where
        F: FnOnce(Option<&LockSurfaceState>) -> T,
    {
        self.with_cached_state(move |state| f(state.last_acked.as_ref().map(|c| &c.state)))
    }

    /// Handles the role specific commit error checking
    ///
    /// This should be called when the underlying WlSurface
    /// handles a wl_surface.commit request.
    pub(crate) fn pre_commit_hook<D: 'static>(_state: &mut D, _dh: &DisplayHandle, surface: &WlSurface) {
        let _span = trace_span!("session-lock-surface pre-commit", surface = %surface.id()).entered();

        compositor::with_states(surface, |states| {
            let role = states.data_map.get::<LockSurfaceData>().unwrap().lock().unwrap();

            if !role.surface.is_alive() {
                return;
            }

            let Some(last_acked) = role.last_acked else {
                role.surface.post_error(
                    ext_session_lock_surface_v1::Error::CommitBeforeFirstAck,
                    "Committed before the first ack_configure.",
                );
                return;
            };
            let LockSurfaceConfigure { state, serial: _ } = &last_acked;

            let mut guard_layer = states.cached_state.get::<LockSurfaceCachedState>();
            let pending = guard_layer.pending();

            // The presence of last_acked always follows the buffer assignment because the
            // surface is not allowed to attach a buffer without acking the initial configure.
            let had_buffer_before = pending.last_acked.is_some();

            let mut guard_surface = states.cached_state.get::<SurfaceAttributes>();
            let surface_attrs = guard_surface.pending();
            let has_buffer = match &surface_attrs.buffer {
                Some(BufferAssignment::NewBuffer(buffer)) => {
                    // Verify buffer size.
                    if let Some(buf_size) = buffer_dimensions(buffer) {
                        let viewport = states
                            .data_map
                            .get::<ViewporterSurfaceState>()
                            .map(|v| v.lock().unwrap());
                        let surface_size = if let Some(dest) = viewport.as_ref().and_then(|_| {
                            let mut guard = states.cached_state.get::<ViewportCachedState>();
                            let viewport_state = guard.pending();
                            viewport_state.dst
                        }) {
                            Size::from((dest.w as u32, dest.h as u32))
                        } else {
                            let scale = surface_attrs.buffer_scale;
                            let transform = surface_attrs.buffer_transform.into();
                            let surface_size = buf_size.to_logical(scale, transform);

                            Size::from((surface_size.w as u32, surface_size.h as u32))
                        };

                        if Some(surface_size) != state.size {
                            role.surface.post_error(
                                ext_session_lock_surface_v1::Error::DimensionsMismatch,
                                "Surface dimensions do not match acked configure.",
                            );
                            return;
                        }
                    }

                    true
                }
                Some(BufferAssignment::Removed) => {
                    role.surface.post_error(
                        ext_session_lock_surface_v1::Error::NullBuffer,
                        "Surface attached a NULL buffer.",
                    );
                    return;
                }
                None => had_buffer_before,
            };

            if has_buffer {
                // The surface remains, or became mapped, track the last acked state.
                pending.last_acked = Some(last_acked);
            } else {
                // The surface remains unmapped, meaning that it's in the initial configure stage.
                pending.last_acked = None;
            }

            // Lock surfaces aren't allowed to attach a null buffer, and therefore to unmap.
        });
    }
}
