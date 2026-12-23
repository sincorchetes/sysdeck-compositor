// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use drm::control::Device as ControlDevice;
use drm::control::atomic::AtomicModeReq;
use drm::control::connector::Interface;
use drm::control::property::ValueType;
use drm::control::{
    AtomicCommitFlags, Mode, PlaneType, connector, crtc, dumbbuffer::DumbBuffer, framebuffer, plane, property,
};

use std::collections::{HashMap, HashSet};
use std::os::unix::io::AsRawFd;
use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicBool, Ordering},
};

use crate::backend::drm::error::AccessError;
use crate::utils::{Coordinate, Rectangle, Transform};
use crate::{
    backend::{
        allocator::format::{get_bpp, get_depth},
        drm::{
            DrmDeviceFd,
            device::DrmDeviceInternal,
            device::atomic::{PropMapping, map_props},
            error::Error,
            plane_type,
        },
    },
    utils::DevPath,
};

use tracing::{debug, info, info_span, instrument, trace, warn};

use super::{PlaneConfig, PlaneState, VrrSupport};
use crate::backend::drm::hdr::HdrOutput;

#[derive(Debug, Clone)]
pub struct State {
    pub active: bool,
    pub mode: Mode,
    pub blob: property::Value<'static>,
    pub vrr: bool,
    /// The HDR output that the connectors are asked for, `None` when the display gets plain SDR
    pub hdr: Option<HdrOutput>,
    /// The number of bits per component that the connectors are forced to, `None` when they are left as they are
    pub max_bpc: Option<u8>,
    pub connectors: HashSet<connector::Handle>,
}

#[derive(Debug)]
pub struct AtomicDrmSurface {
    pub(in crate::backend::drm) fd: Arc<DrmDeviceInternal>,
    pub(super) active: Arc<AtomicBool>,
    crtc: crtc::Handle,
    plane: plane::Handle,
    used_planes: Mutex<HashSet<plane::Handle>>,
    prop_mapping: Arc<RwLock<PropMapping>>,
    state: RwLock<State>,
    pending: RwLock<State>,
    /// The value of `max bpc` that each connector had before it was forced
    max_bpc_originals: Mutex<HashMap<connector::Handle, u64>>,
    /// Whether page flips are asked to be done at once, without waiting for the vertical blank
    /// (`DRM_MODE_PAGE_FLIP_ASYNC`): the picture may tear, and the latency is the least.
    async_page_flips: AtomicBool,
    pub(super) span: tracing::Span,
}

mod blob;
mod clear;
mod commit;
mod connectors;
mod construct;
mod hdr;
mod hdr_props;
mod max_bpc;
mod max_bpc_props;
mod mode;
mod request;
mod request_build;
mod request_plane;
mod state;
mod test_buffer;
mod test_wanted;
#[cfg(test)]
mod tests;

use blob::*;
use request::*;
use test_buffer::*;
