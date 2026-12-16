// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Implementation of backend traits for types provided by `winit`
//!
//! This module provides the appropriate implementations of the backend
//! interfaces for running a compositor as a Wayland client using [`winit`].
//!
//! ## Usage
//!
//! The backend is initialized using one of the [`init`], [`init_from_attributes`] or
//! [`init_from_attributes_with_gl_attr`] functions, depending on the amount of control
//! you want on the initialization of the backend. These functions will provide you
//! with two objects:
//!
//! - a [`WinitGraphicsBackend`], which can give you an implementation of a [`Renderer`](crate::backend::renderer::Renderer)
//!   (or even [`GlesRenderer`]) through its `renderer` method in addition to further
//!   functionality to access and manage the created winit-window.
//! - a [`WinitEventLoop`], which dispatches some [`WinitEvent`] from the host graphics server.
//!
//! The other types in this module are the instances of the associated types of these
//! two traits for the winit backend.

use std::io::Error as IoError;
use std::mem;
use std::os::unix::io::{AsFd, BorrowedFd};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long to wait for the window to be created before giving up
const WINDOW_CREATION_TIMEOUT: Duration = Duration::from_secs(10);

use calloop::generic::Generic;
use calloop::{EventSource, Interest, PostAction, Readiness, Token};
use tracing::{debug, info, info_span, instrument, trace, warn};
use wayland_egl as wegl;
use winit::dpi::LogicalPosition;
use winit::event::TouchPhase;
use winit::platform::scancode::PhysicalKeyExtScancode;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ButtonSource, ElementState, PointerKind, PointerSource, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop, pump_events::PumpStatus},
    window::{Window as WinitWindow, WindowAttributes, WindowId},
};

use crate::{
    backend::{
        egl::{
            EGLContext, EGLSurface, Error as EGLError,
            context::{GlAttributes, PixelFormatRequirements},
            display::EGLDisplay,
        },
        input::{InputEvent, InputTime},
        renderer::{
            Bind,
            gles::{GlesError, GlesRenderer},
        },
    },
    utils::{Physical, Rectangle, Size},
};

mod input;

pub use self::input::*;

mod app;
mod error;
mod event_loop;
mod graphics;
mod init;
mod source;

use app::*;
pub use error::*;
pub use event_loop::*;
pub use graphics::*;
pub use init::*;
pub use source::*;
