// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The buffer constraints of a capture and their validation

use super::*;

/// Buffer constraints that the compositor requires for capture.
///
/// Clients must allocate buffers matching these constraints.
#[derive(Debug, Clone)]
pub struct BufferConstraints {
    /// Required buffer size in pixels.
    pub size: Size<i32, BufferCoords>,
    /// Supported SHM buffer formats.
    pub shm: Vec<wl_shm::Format>,
    /// DMA-BUF constraints, if DMA-BUF capture is supported.
    #[cfg(feature = "backend_drm")]
    pub dma: Option<DmabufConstraints>,
}

/// DMA-BUF specific constraints.
#[cfg(feature = "backend_drm")]
#[derive(Debug, Clone)]
pub struct DmabufConstraints {
    /// The DRM render node for buffer allocation.
    pub node: DrmNode,
    /// Supported format/modifier combinations.
    pub formats: Vec<(Fourcc, Vec<Modifier>)>,
}

// ============================================================================
// Buffer validation
// ============================================================================

/// Validate that a buffer meets the capture constraints.
///
/// Returns `Ok(())` if the buffer is valid, or a `FailureReason` if not.
pub(super) fn validate_buffer(
    buffer: &WlBuffer,
    constraints: &BufferConstraints,
) -> Result<(), FailureReason> {
    match buffer_type(buffer) {
        Some(BufferType::Shm) => validate_shm_buffer(buffer, constraints),
        #[cfg(feature = "backend_drm")]
        Some(BufferType::Dma) => validate_dmabuf(buffer, constraints),
        _ => Err(FailureReason::BufferConstraints),
    }
}

/// Validate an SHM buffer against constraints.
pub(super) fn validate_shm_buffer(
    buffer: &WlBuffer,
    constraints: &BufferConstraints,
) -> Result<(), FailureReason> {
    with_buffer_contents(buffer, |_, _, data| {
        if data.width < constraints.size.w || data.height < constraints.size.h {
            return Err(FailureReason::BufferConstraints);
        }

        if !constraints.shm.contains(&data.format) {
            return Err(FailureReason::BufferConstraints);
        }

        Ok(())
    })
    .map_err(|_| FailureReason::BufferConstraints)?
}

/// Validate a DMA-BUF against constraints.
#[cfg(feature = "backend_drm")]
pub(super) fn validate_dmabuf(
    buffer: &WlBuffer,
    constraints: &BufferConstraints,
) -> Result<(), FailureReason> {
    let dmabuf = get_dmabuf(buffer).map_err(|_| FailureReason::BufferConstraints)?;

    let dma_constraints = constraints.dma.as_ref().ok_or(FailureReason::BufferConstraints)?;

    let size = dmabuf.size();
    if size.w < constraints.size.w || size.h < constraints.size.h {
        return Err(FailureReason::BufferConstraints);
    }

    let format = dmabuf.format();
    let format_valid = dma_constraints
        .formats
        .iter()
        .any(|(f, modifiers)| *f == format.code && modifiers.contains(&format.modifier));

    if !format_valid {
        return Err(FailureReason::BufferConstraints);
    }

    Ok(())
}

// ============================================================================
// Session types
// ============================================================================
