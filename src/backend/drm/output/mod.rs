// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Device-wide synchronization helpers

use std::{
    collections::HashMap,
    fmt,
    marker::PhantomData,
    os::fd::AsFd,
    sync::{Arc, Mutex, PoisonError, RwLock, RwLockWriteGuard, TryLockError},
};

use drm::control::{self, Mode, connector, crtc};
use drm_fourcc::{DrmFormat, DrmFourcc, DrmModifier};

use crate::{
    backend::{
        allocator::{
            Allocator,
            dmabuf::{AsDmabuf, Dmabuf},
            gbm::GbmDevice,
        },
        renderer::{Bind, Color32F, DebugFlags, Renderer, RendererSuper, Texture, element::RenderElement},
    },
    output::OutputModeSource,
};

use super::{
    DrmDevice, DrmError, Planes,
    compositor::{
        DrmCompositor, FrameError, FrameFlags, FrameResult, PrimaryPlaneElement, RenderFrameError,
        RenderFrameErrorType, RenderFrameResult,
    },
    exporter::ExportFramebuffer,
};

mod drm_output;
mod error;
mod helpers;
mod locked_init;
mod locked_modes;
mod manager;
mod output_formats;
mod render_elements;

pub use drm_output::*;
pub use error::*;
use helpers::*;
pub use manager::*;
pub use output_formats::EmptyOutputFormats;
use output_formats::{OutputFormats, formats_for};
pub use render_elements::*;
