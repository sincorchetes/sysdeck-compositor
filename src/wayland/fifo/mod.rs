// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Utilities for handling the `wp-fifo` protocol
//!
//! ## How to use it
//!
//! ### Initialization
//!
//! To initialize this implementation create the [`FifoManagerState`] and store it inside your `State` struct.
//!
//! ```
//! use sysdeck_compositor::wayland::compositor;
//! use sysdeck_compositor::wayland::fifo::FifoManagerState;
//!
//! # struct State { fifo_manager_state: FifoManagerState }
//! # let mut display = wayland_server::Display::<State>::new().unwrap();
//! // Create the compositor state
//! let fifo_manager_state = FifoManagerState::new::<State>(
//!     &display.handle(),
//! );
//!
//! // insert the FifoManagerState into your state
//! // ..
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//!
//! // You're now ready to go!
//! ```
//!
//! ### Use the fifo state
//!
//! Whenever the client commits a surface content update requesting to wait on a previously set barrier
//! through [`wp_fifo_v1::Request::WaitBarrier`] the implementation will place a [`Blocker`](crate::wayland::compositor::Blocker)
//! on the surface.
//! A surface content update requesting to set a barrier through [`wp_fifo_v1::Request::SetBarrier`] will update the barrier
//! a later commit can use to wait on.
//!
//! It is your responsibility to query for a set barrier on a surface and signal it to allow clients to make forward progress.
//!
//! You can query the current barrier and signal it as shown in the following example:
//!
//! ```no_run
//! # use wayland_server::{backend::ObjectId, protocol::wl_surface, Resource};
//! use sysdeck_compositor::wayland::compositor;
//! use sysdeck_compositor::wayland::fifo::FifoBarrierCachedState;
//! # struct State;
//! # let mut display = wayland_server::Display::<State>::new().unwrap();
//! # let dh = display.handle();
//! # let surface = wl_surface::WlSurface::from_id(&dh, ObjectId::null()).unwrap();
//! compositor::with_states(&surface, |states| {
//!     let fifo_barrier = states
//!         .cached_state
//!         .get::<FifoBarrierCachedState>()
//!         .current()
//!         .barrier
//!         .take();
//!     
//!     if let Some(fifo_barrier) = fifo_barrier {
//!         fifo_barrier.signal();
//!         // ..signal blocker cleared
//!     }
//! });
//! ```
//!
//! ### Unmanaged mode
//!
//! If for some reason the integrated solution for fifo does not suit your needs
//! you can create an unmanaged version with [`FifoManagerState::unmanaged`].
//! In this case it is your responsibility to listen for surface commits and place blockers
//! accordingly to the spec.
//!
//! The double buffered fifo state can be retrieved like shown in the following example:
//!
//! ```no_run
//! # let surface: wayland_server::protocol::wl_surface::WlSurface = todo!();
//! use sysdeck_compositor::wayland::compositor;
//! use sysdeck_compositor::wayland::fifo::FifoCachedState;
//!
//! let fifo_state = compositor::with_states(&surface, |states| {
//!     *states.cached_state.get::<FifoCachedState>().pending()
//! });
//! ```
use std::cell::RefCell;

use wayland_protocols::wp::fifo::v1::server::{
    wp_fifo_manager_v1::{self, WpFifoManagerV1},
    wp_fifo_v1::{self, WpFifoV1},
};
use wayland_server::{
    DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, Weak, backend::GlobalId,
    protocol::wl_surface::WlSurface,
};

use crate::wayland::{
    Dispatch2, GlobalDispatch2,
    compositor::{add_blocker, add_pre_commit_hook},
};

use super::compositor::{Barrier, Cacheable, is_sync_subsurface, with_states};

mod manager;
mod object;
mod state;

pub use manager::*;
pub use object::*;
pub use state::*;

#[cfg(test)]
mod wire_tests;
