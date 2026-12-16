// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Bounds checks of the planes of a dmabuf

use super::*;

/// What `create_dmabuf` needs to know about a plane to see if it fits in its file
#[derive(Debug, Clone, Copy)]
pub(super) struct PlaneBounds {
    pub(super) index: u32,
    pub(super) offset: u32,
    pub(super) stride: u32,
    /// The size of the file behind the plane, if it can be known (a pipe cannot be measured)
    pub(super) file_size: Option<u64>,
}

/// The size of the file behind a plane, the position in it left where it was
pub(super) fn file_size(fd: &impl rustix::fd::AsFd) -> Option<u64> {
    let size = seek(fd, SeekFrom::End(0)).ok()?;
    // Reset seek point
    let _ = seek(fd, SeekFrom::Start(0));
    Some(size)
}

/// Checks the size of a buffer and its planes the way the protocol asks
///
/// The numbers come from the client, so no sum or product of them is done in a type that could wrap.
pub(super) fn check_bounds(
    width: i32,
    height: i32,
    planes: &[PlaneBounds],
) -> Result<(), (zwp_linux_buffer_params_v1::Error, String)> {
    use zwp_linux_buffer_params_v1::Error;

    // Width and height must be positive
    if width < 1 {
        return Err((Error::InvalidDimensions, "invalid width".into()));
    }
    if height < 1 {
        return Err((Error::InvalidDimensions, "invalid height".into()));
    }

    for plane in planes {
        // The end of the plane has to be an offset of the plane, which is 32 bits wide
        let end = u64::from(plane.stride) * height as u64 + u64::from(plane.offset);
        if end > u64::from(u32::MAX) {
            return Err((
                Error::OutOfBounds,
                format!("Size overflow for plane {}.", plane.index),
            ));
        }

        let Some(size) = plane.file_size else {
            continue;
        };

        if u64::from(plane.offset) > size {
            return Err((
                Error::OutOfBounds,
                format!("Invalid offset {} for plane {}.", plane.offset, plane.index),
            ));
        }

        if u64::from(plane.offset) + u64::from(plane.stride) > size {
            return Err((
                Error::OutOfBounds,
                format!("Invalid stride {} for plane {}.", plane.stride, plane.index),
            ));
        }

        // Planes > 0 can be subsampled, in which case 'size' will be smaller than expected.
        if plane.index == 0 && end > size {
            return Err((
                Error::OutOfBounds,
                format!(
                    "Invalid stride ({}) or height ({}) for plane {}.",
                    plane.stride, height, plane.index
                ),
            ));
        }
    }

    Ok(())
}

pub(super) fn dmabuf_flags_from_wire(raw: u32) -> DmabufFlags {
    DmabufFlags::from_bits_retain(raw)
}
