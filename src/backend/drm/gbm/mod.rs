// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Utilities to attach [`framebuffer::Handle`]s to gbm backed buffers

use std::os::unix::io::AsFd;

use thiserror::Error;

use drm::{
    buffer::PlanarBuffer,
    control::{Device, FbCmd2Flags, framebuffer},
};
use drm_fourcc::DrmModifier;
use tracing::{trace, warn};
#[cfg(feature = "wayland_frontend")]
use wayland_server::protocol::wl_buffer::WlBuffer;

#[cfg(feature = "wayland_frontend")]
use crate::backend::allocator::Buffer;
use crate::backend::{
    allocator::{
        Fourcc,
        dmabuf::Dmabuf,
        format::{get_bpp, get_depth, get_opaque},
        gbm::GbmBuffer,
    },
    drm::DrmDeviceFd,
};
use crate::utils::DevPath;

use super::{Framebuffer, error::AccessError, warn_legacy_fb_export};

mod from_buffer;
mod gbm_framebuffer;
mod internal;
mod planar;
#[cfg(test)]
mod planar_tests;

pub use from_buffer::*;
pub use gbm_framebuffer::*;
use internal::*;
use planar::*;
