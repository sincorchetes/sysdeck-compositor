// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Image copy capture protocol (screencopy)
//!
//! This module implements the `ext-image-copy-capture-v1` protocol, which allows
//! clients to capture the contents of outputs, toplevels, or other image sources.
//!
//! ## Overview
//!
//! The protocol works as follows:
//!
//! 1. Client creates a capture session from an [`ImageCaptureSource`]
//! 2. Compositor sends buffer constraints (size, formats) via the session
//! 3. Client allocates a matching buffer
//! 4. Client creates a frame, attaches the buffer, and requests capture
//! 5. Compositor renders to the buffer and signals completion
//!
//! ## How to use it
//!
//! ```no_run
//! use sysdeck_compositor::wayland::image_copy_capture::{
//!     ImageCopyCaptureState, ImageCopyCaptureHandler, BufferConstraints,
//!     Session, SessionRef, Frame,
//! };
//! use sysdeck_compositor::wayland::image_capture_source::{
//!     ImageCaptureSourceState, ImageCaptureSourceHandler, ImageCaptureSource,
//!     OutputCaptureSourceState, OutputCaptureSourceHandler,
//! };
//! use sysdeck_compositor::output::Output;
//!
//! pub struct State {
//!     image_capture_source: ImageCaptureSourceState,
//!     output_capture_source: OutputCaptureSourceState,
//!     image_copy_capture: ImageCopyCaptureState,
//! }
//!
//! impl ImageCopyCaptureHandler for State {
//!     fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState {
//!         &mut self.image_copy_capture
//!     }
//!
//!     fn capture_constraints(&mut self, source: &ImageCaptureSource) -> Option<BufferConstraints> {
//!         // Return buffer constraints for the given source
//!         // Return None to reject capture of this source
//!         todo!()
//!     }
//!
//!     fn new_session(&mut self, session: Session) {
//!         // Store the session for later use
//!     }
//!
//!     fn frame(&mut self, session: &SessionRef, frame: Frame) {
//!         // Perform the actual capture
//!         // Call frame.success(...) or frame.fail(...) when done
//!     }
//! }
//!
//! # impl ImageCaptureSourceHandler for State {}
//! # impl OutputCaptureSourceHandler for State {
//! #     fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
//! #         &mut self.output_capture_source
//! #     }
//! #     fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
//! #         source.user_data().insert_if_missing(|| output.downgrade());
//! #     }
//! # }
//!
//! # let mut display = wayland_server::Display::<State>::new().unwrap();
//! # let display_handle = display.handle();
//! let state = ImageCopyCaptureState::new::<State>(&display_handle);
//!
//! sysdeck_compositor::delegate_dispatch2!(State);
//! ```
//!
//! ## Session Lifecycle
//!
//! Sessions are managed using RAII patterns:
//!
//! - [`Session`] is an owned wrapper that sends `stopped` when dropped
//! - [`SessionRef`] is a cloneable reference for passing to frame handlers
//! - When a session is stopped (by dropping or explicit `stop()`), all pending frames are failed
//!
//! The same pattern applies to [`CursorSession`] and [`CursorSessionRef`].

// Based on cosmic-comp's screencopy implementation by Victoria Brekenfeld (@Drakulix)
// and Ian Douglas Scott (@ids1024) at System76.
// Original source: https://github.com/pop-os/cosmic-comp/blob/master/src/wayland/protocols/screencopy.rs

use std::{
    ops,
    sync::{Arc, Mutex},
    time::Duration,
};

use wayland_protocols::ext::image_copy_capture::v1::server::{
    ext_image_copy_capture_cursor_session_v1::{self, ExtImageCopyCaptureCursorSessionV1},
    ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1, FailureReason},
    ext_image_copy_capture_manager_v1::{self, ExtImageCopyCaptureManagerV1},
    ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, Weak,
    backend::GlobalId,
    protocol::{wl_buffer::WlBuffer, wl_pointer::WlPointer, wl_shm},
};

#[cfg(feature = "backend_drm")]
use crate::backend::{
    allocator::{Buffer as AllocBuffer, Fourcc, Modifier},
    drm::DrmNode,
};
use crate::utils::{Buffer as BufferCoords, IsAlive, Rectangle, Size, Transform, user_data::UserDataMap};
use crate::wayland::image_capture_source::ImageCaptureSource;

// Buffer validation imports
use crate::backend::renderer::{BufferType, buffer_type};
#[cfg(feature = "backend_drm")]
use crate::wayland::dmabuf::get_dmabuf;
use crate::wayland::shm::with_buffer_contents;
use crate::wayland::{Dispatch2, GlobalData, GlobalDispatch2};

// Re-export FailureReason for convenience
pub use wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_frame_v1::FailureReason as CaptureFailureReason;

mod constraints;
mod cursor_session;
mod dispatch_frame;
mod dispatch_manager;
mod dispatch_session;
mod frame;
mod handler;
mod session;
mod state;

pub use constraints::*;
pub use cursor_session::*;
pub use frame::*;
pub use handler::*;
pub use session::*;
pub use state::*;

#[cfg(test)]
mod tests;
