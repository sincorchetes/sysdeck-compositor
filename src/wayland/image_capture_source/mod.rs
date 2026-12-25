// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Image capture source protocol
//!
//! This module implements the `ext-image-capture-source-v1` protocol, which provides
//! opaque image capture source objects that can be created from outputs, toplevels,
//! or custom compositor-defined sources.
//!
//! ## Architecture
//!
//! This implementation is **modular**. Each source type (output, toplevel, custom) has
//! its own independent state and handler:
//!
//! - [`ImageCaptureSourceState`] + [`ImageCaptureSourceHandler`]: Core source handling
//! - [`OutputCaptureSourceState`] + [`OutputCaptureSourceHandler`]: Output capture sources
//! - [`ToplevelCaptureSourceState`] + [`ToplevelCaptureSourceHandler`]: Toplevel capture sources
//!
//! Compositors only implement the source types they need. Custom source types (like
//! workspace capture) can be implemented by compositors using [`ImageCaptureSource::new()`]
//! directly.
//!
//! ## How to use it
//!
//! ### Output Capture Only
//!
//! ```no_run
//! use sysdeck_compositor::output::Output;
//! use sysdeck_compositor::wayland::image_capture_source::{
//!     ImageCaptureSourceState, ImageCaptureSourceHandler, ImageCaptureSource,
//!     OutputCaptureSourceState, OutputCaptureSourceHandler,
//! };
//!
//! pub struct State {
//!     image_capture_source: ImageCaptureSourceState,
//!     output_capture_source: OutputCaptureSourceState,
//! }
//!
//! impl ImageCaptureSourceHandler for State {
//!     fn source_destroyed(&mut self, source: ImageCaptureSource) {
//!         // Optional: clean up compositor-side state
//!     }
//! }
//!
//! impl OutputCaptureSourceHandler for State {
//!     fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
//!         &mut self.output_capture_source
//!     }
//!
//!     fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
//!         source.user_data().insert_if_missing(|| output.downgrade());
//!     }
//! }
//!
//! # let mut display = wayland_server::Display::<State>::new().unwrap();
//! # let display_handle = display.handle();
//!
//! let image_capture_source = ImageCaptureSourceState::new();
//! let output_capture_source = OutputCaptureSourceState::new::<State>(&display_handle);
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//! ```
//!
//! ### With Toplevel Capture
//!
//! ```no_run
//! use sysdeck_compositor::output::Output;
//! use sysdeck_compositor::wayland::image_capture_source::{
//!     ImageCaptureSourceState, ImageCaptureSourceHandler, ImageCaptureSource,
//!     OutputCaptureSourceState, OutputCaptureSourceHandler,
//!     ToplevelCaptureSourceState, ToplevelCaptureSourceHandler,
//! };
//! use sysdeck_compositor::wayland::foreign_toplevel_list::ForeignToplevelHandle;
//!
//! pub struct State {
//!     image_capture_source: ImageCaptureSourceState,
//!     output_capture_source: OutputCaptureSourceState,
//!     toplevel_capture_source: ToplevelCaptureSourceState,
//! }
//!
//! impl ImageCaptureSourceHandler for State {
//!     fn source_destroyed(&mut self, source: ImageCaptureSource) {
//!         // Optional cleanup
//!     }
//! }
//!
//! impl OutputCaptureSourceHandler for State {
//!     fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
//!         &mut self.output_capture_source
//!     }
//!
//!     fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
//!         source.user_data().insert_if_missing(|| output.downgrade());
//!     }
//! }
//!
//! impl ToplevelCaptureSourceHandler for State {
//!     fn toplevel_capture_source_state(&mut self) -> &mut ToplevelCaptureSourceState {
//!         &mut self.toplevel_capture_source
//!     }
//!
//!     fn toplevel_source_created(&mut self, source: ImageCaptureSource, toplevel: ForeignToplevelHandle) {
//!         source.user_data().insert_if_missing(|| toplevel.downgrade());
//!     }
//! }
//!
//! # let mut display = wayland_server::Display::<State>::new().unwrap();
//! # let display_handle = display.handle();
//!
//! let image_capture_source = ImageCaptureSourceState::new();
//! let output_capture_source = OutputCaptureSourceState::new::<State>(&display_handle);
//! let toplevel_capture_source = ToplevelCaptureSourceState::new::<State>(&display_handle);
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//! ```
//!
//! ### Custom Capture Sources
//!
//! Compositors can implement custom source types (e.g., workspace capture) by handling
//! their own protocol and creating sources directly:
//!
//! ```ignore
//! // In your custom protocol's create_source request handler:
//! fn handle_workspace_create_source(&mut self, workspace: &WorkspaceHandle, source_id: New<ExtImageCaptureSourceV1>) {
//!     let source = ImageCaptureSource::new();
//!     source.user_data().insert_if_missing(|| MyWorkspaceData::from(workspace));
//!     data_init.init(source_id, ImageCaptureSourceData { source });
//! }
//! ```

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use wayland_protocols::ext::image_capture_source::v1::server::{
    ext_foreign_toplevel_image_capture_source_manager_v1::{
        self, ExtForeignToplevelImageCaptureSourceManagerV1,
    },
    ext_image_capture_source_v1::{self, ExtImageCaptureSourceV1},
    ext_output_image_capture_source_manager_v1::{self, ExtOutputImageCaptureSourceManagerV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, Weak, backend::GlobalId,
};

use crate::output::Output;
use crate::utils::user_data::UserDataMap;
use crate::wayland::foreign_toplevel_list::ForeignToplevelHandle;
use crate::wayland::{Dispatch2, GlobalData, GlobalDispatch2};

mod core_state;
mod core_types;
mod output;
mod toplevel;

pub use core_state::*;
pub use core_types::*;
pub use output::*;
pub use toplevel::*;

#[cfg(test)]
mod wire_tests;
