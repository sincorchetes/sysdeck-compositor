// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The wp_fifo_manager global and its dispatch.

use super::*;

/// State for the [`WpFifoManagerV1`] global
#[derive(Debug)]
pub struct FifoManagerState {
    pub(super) global: GlobalId,
    pub(super) is_managed: bool,
}

impl FifoManagerState {
    /// Create a new [`WpFifoManagerV1`] global
    //
    /// The id provided by [`FifoManagerState::global`] may be used to
    /// remove or disable this global in the future.
    pub fn new<D>(display: &DisplayHandle) -> Self
    where
        D: GlobalDispatch<WpFifoManagerV1, FifoManagerData>,
        D: Dispatch<WpFifoManagerV1, FifoManagerData>,
        D: 'static,
    {
        Self::new_internal::<D>(display, true)
    }

    /// Create a new unmanaged [`WpFifoManagerV1`] global
    //
    /// The id provided by [`FifoManagerState::global`] may be used to
    /// remove or disable this global in the future.
    pub fn unmanaged<D>(display: &DisplayHandle) -> Self
    where
        D: GlobalDispatch<WpFifoManagerV1, FifoManagerData>,
        D: Dispatch<WpFifoManagerV1, FifoManagerData>,
        D: 'static,
    {
        Self::new_internal::<D>(display, false)
    }

    pub(super) fn new_internal<D>(display: &DisplayHandle, is_managed: bool) -> Self
    where
        D: GlobalDispatch<WpFifoManagerV1, FifoManagerData>,
        D: 'static,
    {
        let global = display.create_global::<D, WpFifoManagerV1, _>(1, FifoManagerData { is_managed });

        Self { global, is_managed }
    }

    /// Returns the id of the [`WpFifoManagerV1`] global.
    pub fn global(&self) -> GlobalId {
        self.global.clone()
    }

    /// Returns if this [`FifoManagerState`] operates in managed mode.
    pub fn is_managed(&self) -> bool {
        self.is_managed
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct FifoManagerData {
    pub(super) is_managed: bool,
}

impl<D> GlobalDispatch2<WpFifoManagerV1, D> for FifoManagerData
where
    D: Dispatch<WpFifoManagerV1, FifoManagerData>,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: New<WpFifoManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, *self);
    }
}

impl<D> Dispatch2<WpFifoManagerV1, D> for FifoManagerData
where
    D: Dispatch<WpFifoV1, FifoData>,
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        resource: &WpFifoManagerV1,
        request: wp_fifo_manager_v1::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_fifo_manager_v1::Request::GetFifo { id, surface } => {
                let (is_initial, has_active_fifo) = with_states(&surface, |states| {
                    let marker = states.data_map.get::<RefCell<FifoMarker>>();
                    (
                        marker.is_none(),
                        marker.map(|m| m.borrow().0.is_some()).unwrap_or(false),
                    )
                });

                // The protocol mandates that only a single fifo object is associated with a surface at all times
                if has_active_fifo {
                    // the error belongs to `wp_fifo_manager_v1`, so it is posted on it and not on the surface
                    resource.post_error(
                        wp_fifo_manager_v1::Error::AlreadyExists,
                        "the surface has already a fifo object associated",
                    );
                    return;
                }

                // Make sure we do not install the hook more then once in case the surface is being reused
                if self.is_managed && is_initial {
                    add_pre_commit_hook::<D, _>(&surface, |_, _, surface| {
                        let fifo_barrier = with_states(surface, |states| {
                            let fifo_state = *states.cached_state.get::<FifoCachedState>().pending();

                            // The pending state will contain any previously set barrier on this surface
                            // In case this commit updates the barrier with `set_barrier`, but also mandates to
                            // wait for a previously set barrier it is important to first retrieve the previously
                            // set barrier to not overwrite it with our own.
                            let fifo_barrier = fifo_state
                                .wait_barrier
                                .then(|| {
                                    states
                                        .cached_state
                                        .get::<FifoBarrierCachedState>()
                                        .pending()
                                        .barrier
                                        .take()
                                })
                                .flatten();

                            // If requested set the barrier for this commit.
                            // The barrier will be available for the next commit requesting to wait on it
                            // in the pending state.
                            // The barrier will also be either put in the current state in case this commit
                            // is not blocked or into a transaction otherwise eventually ending in the current
                            // state when it is unblocked.
                            if fifo_state.set_barrier {
                                states
                                    .cached_state
                                    .get::<FifoBarrierCachedState>()
                                    .pending()
                                    .barrier = Some(Barrier::new(false));
                            }

                            fifo_barrier
                        });

                        if let Some(barrier) = fifo_barrier {
                            // If multiple consecutive commits only call wait_barrier, but not set_barrier
                            // we might end up with the same barrier in multiple commits. It could happen
                            // that the barrier is already signaled in which case there is no need to
                            // further delay this commit
                            //
                            // In addition the spec also defines that the constraint must be ignored for
                            // sync subsurfaces
                            let skip = barrier.is_signaled() || is_sync_subsurface(surface);
                            if !skip {
                                add_blocker(surface, barrier);
                            }
                        }
                    });
                }

                let fifo: WpFifoV1 = data_init.init(id, FifoData(surface.downgrade()));

                with_states(&surface, |states| {
                    states
                        .data_map
                        .get_or_insert(|| RefCell::new(FifoMarker(None)))
                        .borrow_mut()
                        .0 = Some(fifo);
                });
            }
            wp_fifo_manager_v1::Request::Destroy => (),
            _ => unreachable!(),
        }
    }
}
