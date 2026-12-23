// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Connectors, modes and options of a surface.

use super::*;
use crate::backend::drm::hdr::{HdrCapabilities, HdrOutput};

impl DrmSurface {
    /// Returns the underlying [`DrmDeviceFd`]
    pub fn device_fd(&self) -> &DrmDeviceFd {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.device_fd(),
        }
    }

    /// Returns the underlying [`crtc`](drm::control::crtc) of this surface
    pub fn crtc(&self) -> crtc::Handle {
        self.crtc
    }

    /// Returns the underlying primary [`plane`](drm::control::plane) of this surface
    pub fn plane(&self) -> plane::Handle {
        self.primary_plane.0.handle
    }

    /// Returns the [`PlaneInfo`] of the underlying primary [`plane`](drm::control::plane) of this surface
    pub fn plane_info(&self) -> &PlaneInfo {
        &self.primary_plane.0
    }

    /// Currently used [`connector`](drm::control::connector)s of this surface
    pub fn current_connectors(&self) -> impl IntoIterator<Item = connector::Handle> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.current_connectors(),
        }
    }

    /// Returns the pending [`connector`](drm::control::connector)s
    /// used after the next [`commit`](DrmSurface::commit) of this surface
    pub fn pending_connectors(&self) -> impl IntoIterator<Item = connector::Handle> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.pending_connectors(),
        }
    }

    /// Tries to add a new [`connector`](drm::control::connector)
    /// to be used after the next commit.
    ///
    /// **Warning**: You need to make sure, that the connector is not used with another surface
    /// or was properly removed via `remove_connector` + `commit` before adding it to another surface.
    /// Behavior if failing to do so is undefined, but might result in rendering errors or the connector
    /// getting removed from the other surface without updating it's internal state.
    ///
    /// Fails if the `connector` is not compatible with the underlying [`crtc`](drm::control::crtc)
    /// (e.g. no suitable [`encoder`](drm::control::encoder) may be found)
    /// or is not compatible with the currently pending
    /// [`Mode`](drm::control::Mode).
    pub fn add_connector(&self, connector: connector::Handle) -> Result<(), Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.add_connector(connector),
        }
    }

    /// Tries to mark a [`connector`](drm::control::connector)
    /// for removal on the next commit.
    pub fn remove_connector(&self, connector: connector::Handle) -> Result<(), Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.remove_connector(connector),
        }
    }

    /// Tries to replace the current connector set with the newly provided one on the next commit.
    ///
    /// Fails if one new `connector` is not compatible with the underlying [`crtc`](drm::control::crtc)
    /// (e.g. no suitable [`encoder`](drm::control::encoder) may be found)
    /// or is not compatible with the currently pending
    /// [`Mode`](drm::control::Mode).
    pub fn set_connectors(&self, connectors: &[connector::Handle]) -> Result<(), Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.set_connectors(connectors),
        }
    }

    /// Returns the currently active [`Mode`](drm::control::Mode)
    /// of the underlying [`crtc`](drm::control::crtc)
    pub fn current_mode(&self) -> Mode {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.current_mode(),
        }
    }

    /// Returns the currently pending [`Mode`](drm::control::Mode)
    /// to be used after the next commit.
    pub fn pending_mode(&self) -> Mode {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.pending_mode(),
        }
    }

    /// Tries to set a new [`Mode`](drm::control::Mode)
    /// to be used after the next commit.
    ///
    /// Fails if the mode is not compatible with the underlying
    /// [`crtc`](drm::control::crtc) or any of the
    /// pending [`connector`](drm::control::connector)s.
    pub fn use_mode(&self, mode: Mode) -> Result<(), Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.use_mode(mode),
        }
    }

    /// Returns if Variable Refresh Rate is advertised as supported by the given connector.
    pub fn vrr_supported(&self, conn: connector::Handle) -> Result<VrrSupport, Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.vrr_supported(conn),
        }
    }

    /// Returns whether the next frame state would set Variable Refresh Rate as enabled.
    pub fn vrr_enabled(&self) -> bool {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.vrr_enabled(),
        }
    }

    /// Tries to set Variable Refresh Rate (VRR) for the next frame.
    ///
    /// Doing so might cause [`DrmSurface::commit_pending`] to return `true`.
    /// Check [`DrmSurface::vrr_supported`], which indicates if VRR can be
    /// used without a modeset on the attached connectors.
    pub fn use_vrr(&self, vrr: bool) -> Result<(), Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.use_vrr(vrr),
        }
    }

    /// What the display of the connector says about HDR
    ///
    /// `None` when it says nothing, or when the connector has no `HDR_OUTPUT_METADATA` or `Colorspace`.
    pub fn hdr_capabilities(&self, conn: connector::Handle) -> Result<Option<HdrCapabilities>, Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.hdr_capabilities(conn),
        }
    }

    /// The HDR output that the next commit asks for, `None` for plain SDR
    pub fn hdr_output(&self) -> Option<HdrOutput> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.hdr_output(),
        }
    }

    /// Tries to set an HDR output, or plain SDR with `None`, for the next commit
    ///
    /// The colorspace of a connector needs a modeset, so [`DrmSurface::commit_pending`] returns `true`
    /// afterwards. The request is tested first: if the kernel refuses it, nothing changes.
    pub fn use_hdr(&self, output: Option<HdrOutput>) -> Result<(), Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.use_hdr(output),
        }
    }

    /// The number of bits per component that the next commit forces on the connectors, `None` when it does not
    pub fn max_bpc(&self) -> Option<u8> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.max_bpc(),
        }
    }

    /// Tries to force a number of bits per component on the connectors (`max bpc`), or to leave them as
    /// they were with `None`, for the next commit
    ///
    /// A display that takes 10 bits may be sent 8 plus dithering unless they are asked for, which shows as
    /// bands in HDR. The change needs a modeset, so [`DrmSurface::commit_pending`] returns `true` afterwards.
    ///
    /// The request is tested first: if the kernel refuses it, or a connector does not accept the value (each
    /// connector has its own range), nothing changes and the error says why. A connector of a cloned output
    /// that has no `max bpc` is left as it is; if none has it, the request is refused.
    ///
    /// The first time a connector is forced its value is kept; `None`, or the connector leaving the surface,
    /// gives it back, brought into what the property accepts then.
    pub fn use_max_bpc(&self, bpc: Option<u8>) -> Result<(), Error> {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.use_max_bpc(bpc),
        }
    }

    /// Asks for the following page flips to be asynchronous (`DRM_MODE_PAGE_FLIP_ASYNC`), which
    /// lets the picture tear but gives the least latency, or not any more.
    ///
    /// Only the atomic api does this; `false` is returned if the surface cannot. The kernel may
    /// still refuse a flip (the driver, or a plane that is not the primary one): the flip then
    /// fails and the caller should turn this off.
    pub fn set_async_page_flips(&self, on: bool) -> bool {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => {
                surf.set_async_page_flips(on);
                true
            }
        }
    }

    /// Whether the following page flips are asked to be asynchronous.
    pub fn async_page_flips(&self) -> bool {
        match &*self.internal {
            DrmSurfaceInternal::Atomic(surf) => surf.async_page_flips(),
        }
    }
}
