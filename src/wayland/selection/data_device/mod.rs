// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Utilities for manipulating the data devices
//!
//! The data device is wayland's abstraction to represent both selection (copy/paste) and
//! drag'n'drop actions. This module provides logic to handle this part of the protocol.
//! Selection and drag'n'drop are per-seat notions.
//!
//! This module provides the freestanding [`set_data_device_focus`] function:
//!   This function sets the data device focus for a given seat; you'd typically call it
//!   whenever the keyboard focus changes, to follow it (for example in the focus hook of your keyboards).
//!
//! Using these two functions is enough for your clients to be able to interact with each other using
//! the data devices.
//!
//! The module also provides additional mechanisms allowing your compositor to see and interact with
//! the contents of the data device:
//!
//! - the freestanding function [`set_data_device_selection`]
//!   allows you to set the contents of the selection for your clients
//!
//! The module defines the role `"dnd_icon"` that is assigned to surfaces used as drag'n'drop icons.
//!
//! ## Initialization
//!
//! To initialize this implementation, create the [`DataDeviceState`], store it inside your `State` struct
//! and implement the [`DataDeviceHandler`] and [`SelectionHandler`], as shown in this example:
//!
//! ```
//! # extern crate wayland_server;
//! # #[macro_use] extern crate sysdeck_compositor;
//! # use sysdeck_compositor::wayland::compositor::{CompositorHandler, CompositorState, CompositorClientState};
//! use sysdeck_compositor::wayland::selection::SelectionHandler;
//! use sysdeck_compositor::wayland::selection::data_device::{WaylandDndGrabHandler, DataDeviceState, DataDeviceHandler};
//! # use sysdeck_compositor::input::{Seat, SeatState, SeatHandler, pointer::CursorImageStatus};
//! # use sysdeck_compositor::reexports::wayland_server::protocol::wl_surface::WlSurface;
//! # use sysdeck_compositor::wayland::pointer_constraints::PointerConstraintsHandler;
//!
//! # struct State { data_device_state: DataDeviceState }
//! # let mut display = wayland_server::Display::<State>::new().unwrap();
//! // Create the data_device state
//! let data_device_state = DataDeviceState::new::<State>(
//!     &display.handle(),
//! );
//!
//! // insert the DataDeviceState into your state
//! // ..
//!
//! // implement the necessary traits
//! # impl CompositorHandler for State {
//! #     fn compositor_state(&mut self) -> &mut CompositorState { unimplemented!() }
//! #     fn client_compositor_state<'a>(&self, client: &'a wayland_server::Client) -> &'a CompositorClientState { unimplemented!() }
//! #     fn commit(&mut self, surface: &wayland_server::protocol::wl_surface::WlSurface) {}
//! # }
//! # impl SeatHandler for State {
//! #     type KeyboardFocus = WlSurface;
//! #     type PointerFocus = WlSurface;
//! #     type TouchFocus = WlSurface;
//! #     fn seat_state(&mut self) -> &mut SeatState<Self> { unimplemented!() }
//! #     fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) { unimplemented!() }
//! #     fn cursor_image(&mut self, seat: &Seat<Self>, image: CursorImageStatus) { unimplemented!() }
//! # }
//! # impl PointerConstraintsHandler for State {}
//! impl WaylandDndGrabHandler for State {
//!     // ... implement `dnd_requested` to handle drag&drop operations
//! }
//! impl SelectionHandler for State {
//!     type SelectionUserData = ();
//! }
//! impl DataDeviceHandler for State {
//!     fn data_device_state(&mut self) -> &mut DataDeviceState { &mut self.data_device_state }
//!     // ... override default implementations here to customize handling ...
//! }
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//!
//! // You're now ready to go!
//! ```

use std::{
    cell::{Ref, RefCell},
    collections::HashMap,
    os::unix::io::OwnedFd,
    sync::{Arc, Mutex},
};

use smallvec::SmallVec;
use tracing::instrument;
use wayland_server::{
    Client, DisplayHandle, GlobalDispatch, Resource,
    backend::{ClientId, GlobalId, Handle, ObjectData, ObjectId, protocol::Message},
    protocol::{
        wl_data_device_manager::{DndAction as WlDndAction, WlDataDeviceManager},
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::WlDataSource,
        wl_seat::WlSeat,
        wl_surface::WlSurface,
    },
};

use crate::{
    backend::input::InputTime,
    input::{
        Seat, SeatHandler,
        dnd::{DndAction, DndFocus, GrabType, OfferData, Source},
    },
    utils::{Logical, Point, Serial},
    wayland::GlobalData,
};

mod destroy;
mod device;
mod source;

use destroy::{AfterDrop, after_drop};

pub use device::{DND_ICON_ROLE, DataDeviceUserData};
pub use source::DataSourceUserData;

use super::{
    SelectionHandler, SelectionTarget, offer::OfferReplySource, seat_data::SeatData,
    source::CompositorSelectionProvider,
};

mod dnd;
mod dnd_focus;
mod handlers;
mod state;
mod traits;

use dnd::*;
pub use state::*;
pub use traits::*;
