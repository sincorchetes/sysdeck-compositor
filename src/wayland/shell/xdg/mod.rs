// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Utilities for handling shell surfaces with the `xdg_shell` protocol
//!
//! This module provides automatic handling of shell surfaces objects, by being registered
//! as a global handler for `xdg_shell`.
//!
//! ## Why use this implementation
//!
//! This implementation can track for you the various shell surfaces defined by the
//! clients by handling the `xdg_shell` protocol.
//!
//! It allows you to easily access a list of all shell surfaces defined by your clients
//! access their associated metadata and underlying `wl_surface`s.
//!
//! This handler only handles the protocol exchanges with the client to present you the
//! information in a coherent and relatively easy to use manner. All the actual drawing
//! and positioning logic of windows is out of its scope.
//!
//! ## How to use it
//!
//! ### Initialization
//!
//! To initialize this handler, create [`XdgShellState`], store it in your `State` struct and
//! implement the [`XdgShellHandler`], as shown in this example:
//!
//! ```no_run
//! # extern crate wayland_server;
//! #
//! use sysdeck_compositor::reexports::wayland_server::protocol::{wl_seat, wl_surface};
//! use sysdeck_compositor::wayland::shell::xdg::{XdgShellState, XdgShellHandler, ToplevelSurface, PopupSurface, PositionerState};
//! use sysdeck_compositor::utils::Serial;
//!
//! # struct State { xdg_shell_state: XdgShellState, seat_state: SeatState<Self> }
//! # let mut display = wayland_server::Display::<State>::new().unwrap();
//! let xdg_shell_state = XdgShellState::new::<State>(
//!     &display.handle(),
//! );
//!
//! // insert the xdg_shell_state into your state
//! // ...
//!
//! // implement the necessary traits
//! impl XdgShellHandler for State {
//!     fn xdg_shell_state(&mut self) -> &mut XdgShellState {
//!         &mut self.xdg_shell_state
//!     }
//!
//!     // handle the shell requests here.
//!     // more optional methods can be used to further customized
//!     fn new_toplevel(&mut self, surface: ToplevelSurface) {
//!         // ...
//!     }
//!     fn new_popup(
//!         &mut self,
//!         surface: PopupSurface,
//!         positioner: PositionerState,
//!     ) {
//!         // ...
//!     }
//!     fn grab(
//!         &mut self,
//!         surface: PopupSurface,
//!         seat: wl_seat::WlSeat,
//!         serial: Serial,
//!     ) {
//!         // ...
//!     }
//!     fn reposition_request(
//!         &mut self,
//!         surface: PopupSurface,
//!         positioner: PositionerState,
//!         token: u32,
//!     ) {
//!         // ...
//!     }
//! }
//!
//! # use sysdeck_compositor::wayland::compositor::{CompositorHandler, CompositorState, CompositorClientState};
//! use sysdeck_compositor::input::{Seat, SeatState, SeatHandler, pointer::CursorImageStatus};
//! # use sysdeck_compositor::wayland::pointer_constraints::PointerConstraintsHandler;
//!
//! # impl CompositorHandler for State {
//! #     fn compositor_state(&mut self) -> &mut CompositorState { unimplemented!() }
//! #     fn client_compositor_state<'a>(&self, client: &'a wayland_server::Client) -> &'a CompositorClientState { unimplemented!() }
//! #     fn commit(&mut self, surface: &wayland_server::protocol::wl_surface::WlSurface) {}
//! # }
//! type Target = wl_surface::WlSurface;
//! impl SeatHandler for State {
//!     type KeyboardFocus = Target;
//!     type PointerFocus = Target;
//!     type TouchFocus = Target;
//!
//!     fn seat_state(&mut self) -> &mut SeatState<Self> {
//!         &mut self.seat_state
//!     }
//!
//!     fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&Target>) {
//!         // handle focus changes, if you need to ...
//!     }
//!     fn cursor_image(&mut self, seat: &Seat<Self>, image: CursorImageStatus) {
//!         // handle new images for the cursor ...
//!     }
//! }
//! # impl PointerConstraintsHandler for State {}
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//!
//! // You're now ready to go!
//! ```
//!
//! ### Access to shell surface and clients data
//!
//! There are mainly 3 kind of objects that you'll manipulate from this implementation:
//!
//! - [`ShellClient`]:
//!   This is a handle representing an instantiation of a shell global
//!   you can associate client-wise metadata to it through an [`UserDataMap`].
//! - [`ToplevelSurface`]:
//!   This is a handle representing a toplevel surface, you can
//!   retrieve a list of all currently alive toplevel surface from the
//!   [`XdgShellState`].
//! - [`PopupSurface`]:
//!   This is a handle representing a popup/tooltip surface. Similarly,
//!   you can get a list of all currently alive popup surface from the
//!   [`XdgShellState`].
//!
//! You'll obtain these objects though two means: either via the callback methods of
//! the [`XdgShellHandler`], or via methods on the [`XdgShellState`].

use crate::utils::alive_tracker::IsAlive;
use crate::utils::{Logical, Point, Rectangle, Size, user_data::UserDataMap};
use crate::utils::{SERIAL_COUNTER, Serial};
use crate::wayland::GlobalData;
use crate::wayland::compositor::Cacheable;
use crate::wayland::compositor::{self, BufferAssignment, SurfaceAttributes};
use crate::wayland::shell::xdg::dialog::ToplevelDialogHint;
use std::cmp::min;
use std::{collections::HashSet, fmt::Debug, sync::Mutex};

use tracing::{error, trace, trace_span};
use wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1;
use wayland_protocols::xdg::shell::server::xdg_positioner::{Anchor, ConstraintAdjustment, Gravity};
use wayland_protocols::xdg::shell::server::xdg_surface;
use wayland_protocols::xdg::shell::server::xdg_wm_base::XdgWmBase;
use wayland_protocols::xdg::shell::server::{xdg_popup, xdg_positioner, xdg_toplevel, xdg_wm_base};
use wayland_server::backend::GlobalId;
use wayland_server::{
    DisplayHandle, GlobalDispatch, Resource,
    protocol::{wl_output, wl_seat, wl_surface},
};

use super::PingError;

pub mod decoration;
pub mod dialog;
mod reparent;

// handlers for the xdg_shell protocol
pub(super) mod handlers;
pub use handlers::{XdgPositionerUserData, XdgShellSurfaceUserData, XdgSurfaceUserData, XdgWmBaseUserData};

/// The role of an XDG toplevel surface.
pub const XDG_TOPLEVEL_ROLE: &str = "xdg_toplevel";

/// The role of an XDG popup surface.
pub const XDG_POPUP_ROLE: &str = "xdg_popup";

// The code is in one file per type; they share the imports of this file through `use super::*`.
mod configure;
mod handler;
mod popup;
mod popup_chain;
mod popup_commit;
mod popup_role;
mod positioner;
mod positioner_constrain;
mod role;
mod shell_client;
mod shell_state;
mod toplevel;
mod toplevel_commit;
mod toplevel_role;
mod toplevel_state;
#[cfg(test)]
pub(crate) mod wire_tests;

pub use self::configure::Configure;
pub use self::handler::XdgShellHandler;
pub use self::popup::{PopupConfigureError, PopupSurface};
pub use self::popup_chain::MAX_POPUP_CHAIN;
pub(crate) use self::popup_chain::is_valid_popup_parent;
pub use self::popup_role::{
    PopupCachedState, PopupConfigure, PopupState, XdgPopupSurfaceData, XdgPopupSurfaceRoleAttributes,
};
pub use self::positioner::PositionerState;
pub use self::shell_client::ShellClient;
pub(crate) use self::shell_client::ShellClientData;
pub use self::shell_state::XdgShellState;
pub use self::toplevel::ToplevelSurface;
pub use self::toplevel_role::{
    ToplevelCachedState, ToplevelConfigure, XdgToplevelSurfaceData, XdgToplevelSurfaceRoleAttributes,
};
pub use self::toplevel_state::{SurfaceCachedState, ToplevelState, ToplevelStateSet, WmCapabilitySet};
