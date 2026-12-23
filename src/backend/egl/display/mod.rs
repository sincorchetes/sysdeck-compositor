// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Type safe native types for safe egl initialisation

use std::{
    collections::HashSet,
    ffi::{CStr, c_int},
    hash::{Hash, Hasher},
    mem::MaybeUninit,
    ops::Deref,
    os::unix::io::{AsRawFd, FromRawFd, OwnedFd},
    sync::{Arc, LazyLock, Mutex, Weak},
};

use indexmap::IndexSet;
use libc::c_void;

use crate::backend::allocator::format::FormatSet;
#[cfg(feature = "backend_drm")]
use crate::backend::egl::EGLDevice;
use crate::{
    backend::{
        allocator::{Buffer as _, Format as DrmFormat, Fourcc, Modifier, dmabuf::Dmabuf},
        egl::{
            EGLError, Error,
            context::{GlAttributes, PixelFormatRequirements},
            ffi,
            ffi::egl::types::EGLImage,
            native::EGLNativeDisplay,
            wrap_egl_call_bool, wrap_egl_call_ptr,
        },
    },
    utils::{Buffer as BufferCoords, Size},
};

use tracing::{debug, error, info, info_span, instrument, trace, warn};

#[derive(Debug, Clone)]
pub(super) struct EGLExtensions {
    extensions: Vec<String>,

    pub(super) has_fences: bool,
    pub(super) has_native_fences: bool,
    has_image_base: bool,
    has_import_dmabuf: bool,
    has_import_dmabuf_modifiers: bool,
    has_export_dmabuf: bool,
}

impl EGLExtensions {
    fn from_display(egl_version: (i32, i32), display: *const c_void) -> Result<Self, Error> {
        Ok(Self::from_list(EGLDisplay::get_extensions(egl_version, display)?))
    }

    fn from_list(extensions: Vec<String>) -> Self {
        let has_fences = extensions.iter().any(|s| s == "EGL_KHR_fence_sync");
        let has_native_fences = has_fences && extensions.iter().any(|s| s == "EGL_ANDROID_native_fence_sync");
        let has_image_base = extensions.iter().any(|s| s == "EGL_KHR_image_base");
        let has_import_dmabuf = extensions.iter().any(|s| s == "EGL_EXT_image_dma_buf_import");
        let has_import_dmabuf_modifiers = extensions
            .iter()
            .any(|s| s == "EGL_EXT_image_dma_buf_import_modifiers");
        let has_export_dmabuf = extensions.iter().any(|s| s == "EGL_MESA_image_dma_buf_export");

        Self {
            extensions,

            has_fences,
            has_native_fences,
            has_image_base,
            has_import_dmabuf,
            has_import_dmabuf_modifiers,
            has_export_dmabuf,
        }
    }

    fn has_extension(&self, extension: &str) -> bool {
        self.extensions.iter().any(|s| s == extension)
    }
}

/// [`EGLDisplay`] represents an initialised EGL environment
#[derive(Debug, Clone)]
pub struct EGLDisplay {
    display: Arc<EGLDisplayHandle>,
    egl_version: (i32, i32),
    pub(super) extensions: EGLExtensions,
    dmabuf_import_formats: FormatSet,
    dmabuf_render_formats: FormatSet,
    surface_type: ffi::EGLint,
    pub(super) span: tracing::Span,
}

mod accessors;
mod config;
mod construct;
mod dmabuf_formats;
mod dmabuf_image;
mod handle;
mod pixel_format;
mod platform;
#[cfg(test)]
mod tests;

use dmabuf_formats::*;
pub use handle::*;
pub use pixel_format::*;
use platform::*;
