// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! EGL context related structs
use std::{
    os::raw::c_int,
    sync::{Arc, atomic::Ordering},
};

use libc::c_void;

use super::{EGLError, Error, MakeCurrentError, ffi, wrap_egl_call_bool, wrap_egl_call_ptr};
use crate::{
    backend::{
        allocator::format::FormatSet,
        egl::{
            EGLSurface,
            display::{EGLDisplay, PixelFormat},
        },
    },
    utils::user_data::UserDataMap,
};

use tracing::{info, info_span, instrument, trace};

/// EGL context for rendering
#[derive(Debug)]
pub struct EGLContext {
    context: ffi::egl::types::EGLContext,
    display: EGLDisplay,
    config_id: ffi::egl::types::EGLConfig,
    pixel_format: Option<PixelFormat>,
    user_data: Arc<UserDataMap>,
    externally_managed: bool,
    pub(crate) span: tracing::Span,
}

// SAFETY: A context can be sent to another thread when this context is not current.
//
// If the context is made current, the safety requirements for calling `EGLDisplay::make_current` must be
// upheld. This means a context which is made current must be unbound (using `unbind`) in order to send this
// context to another thread.
unsafe impl Send for EGLContext {}

mod accessors;
#[cfg(test)]
mod attribute_tests;
mod attributes;
mod construct;
mod current;
mod priority;

pub use attributes::*;
pub use priority::*;
