// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::io;
use std::os::unix::io::{AsFd, BorrowedFd};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use drm::Device as BasicDevice;
use drm::control::{Device as ControlDevice, Mode, connector, crtc, framebuffer, plane};

use libc::dev_t;

pub(super) mod atomic;
use super::{DrmDeviceFd, PlaneClaim, PlaneInfo, Planes, device::PlaneClaimStorage, error::Error};
use crate::utils::{Buffer, Physical, Rectangle, Transform};
use atomic::AtomicDrmSurface;

/// An open crtc + plane combination that can be used for scan-out
#[derive(Debug)]
pub struct DrmSurface {
    // This field is only read when 'backend_session' is enabled
    #[allow(dead_code)]
    pub(super) dev_id: dev_t,
    pub(super) crtc: crtc::Handle,
    pub(super) planes: Planes,
    pub(super) internal: Arc<DrmSurfaceInternal>,
    pub(super) plane_claim_storage: PlaneClaimStorage,
    pub(super) primary_plane: (PlaneInfo, PlaneClaim),
}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum DrmSurfaceInternal {
    Atomic(AtomicDrmSurface),
}

impl AsFd for DrmSurface {
    fn as_fd(&self) -> BorrowedFd<'_> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.fd.as_fd(),
        }
    }
}
impl BasicDevice for DrmSurface {}
impl ControlDevice for DrmSurface {}

mod plane_damage;
mod plane_state;
mod surface_commit;
mod surface_config;

pub use plane_damage::*;
pub use plane_state::*;
