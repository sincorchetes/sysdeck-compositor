// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Copying an element into the buffer of the cursor plane

use super::*;

#[profiling::function]
pub(super) fn copy_element_to_cursor_bo<R, E>(
    renderer: &mut R,
    element: &E,
    element_size: Size<i32, Physical>,
    cursor_size: Size<i32, Physical>,
    output_transform: Transform,
    bo: &mut GbmBuffer,
) -> bool
where
    R: Renderer,
    E: RenderElement<R>,
{
    // Without access to the underlying storage we can not copy anything
    let Some(underlying_storage) = element.underlying_storage(renderer) else {
        return false;
    };

    let element_src = element.src();
    let element_scale = element_src.size / element_size.to_f64();

    // We only copy if no crop, scale or transform is active
    if element_src.loc != Point::default()
        || element_scale != Scale::from(1f64)
        || element.transform() != Transform::Normal
        || output_transform != Transform::Normal
    {
        return false;
    }

    let bo_format = bo.format().code;

    // A cursor that does not fit the plane cannot be copied to it.
    let (Ok(width), Ok(height)) = (usize::try_from(element_size.w), usize::try_from(element_size.h)) else {
        return false;
    };
    if element_size.w > cursor_size.w || element_size.h > cursor_size.h {
        return false;
    }

    let mut copy_to_bo = |src: &[u8], src_stride: usize| -> bool {
        bo.map_mut(0, 0, cursor_size.w as u32, cursor_size.h as u32, |mbo| {
            // The stride of the mapping, which is not always the one of the buffer.
            let dst_stride = mbo.stride() as usize;
            copy_cursor_rows(src, src_stride, mbo.buffer_mut(), dst_stride, width, height)
        })
        .unwrap_or(false)
    };

    match underlying_storage {
        UnderlyingStorage::Wayland(buffer) => {
            // Only shm buffers are supported for copy
            shm::with_buffer_contents(buffer, |ptr, len, data| {
                let Some(format) = shm::shm_format_to_fourcc(data.format) else {
                    return false;
                };

                if format != bo_format {
                    return false;
                };

                let (Ok(stride), Ok(rows), Ok(offset)) = (
                    usize::try_from(data.stride),
                    usize::try_from(data.height),
                    usize::try_from(data.offset),
                ) else {
                    return false;
                };
                let Some(expected_len) = stride.checked_mul(rows) else {
                    return false;
                };
                if offset.checked_add(expected_len).is_none_or(|end| end > len) {
                    return false;
                };

                // SAFETY: `offset + expected_len` is not past `len`, the size of the pool that
                // `ptr` points to, as checked just above.
                copy_to_bo(
                    unsafe { std::slice::from_raw_parts(ptr.add(offset), expected_len) },
                    stride,
                )
            })
            .unwrap_or(false)
        }
        UnderlyingStorage::Memory(memory) => {
            if memory.format() != bo_format {
                return false;
            };

            let Ok(stride) = usize::try_from(memory.stride()) else {
                return false;
            };
            copy_to_bo(memory, stride)
        }
        UnderlyingStorage::SolidColor(_) => false,
    }
}

/// Copies the top left `width` x `height` pixels of an image into a cursor buffer.
///
/// The numbers come from a client, so everything is checked: the stride of its buffer is only
/// known to be at least the width of a row, and the buffer can be much bigger than the cursor
/// plane (the element can be a crop of it). Only `width` pixels of each row and `height` rows
/// are read and written, and the rest of `dst` is cleared, so that the plane is transparent where
/// the cursor is not. Returns `false` if the rows do not fit in `src` or in `dst`.
pub(super) fn copy_cursor_rows(
    src: &[u8],
    src_stride: usize,
    dst: &mut [u8],
    dst_stride: usize,
    width: usize,
    height: usize,
) -> bool {
    // The cursor buffer is always `Argb8888`.
    const BYTES_PER_PIXEL: usize = 4;

    let Some(row_bytes) = width.checked_mul(BYTES_PER_PIXEL) else {
        return false;
    };
    if width == 0 || height == 0 || row_bytes > src_stride || row_bytes > dst_stride {
        return false;
    }

    dst.fill(0);
    for row in 0..height {
        let Some(src_row) = row
            .checked_mul(src_stride)
            .and_then(|start| src.get(start..start.checked_add(row_bytes)?))
        else {
            return false;
        };
        let Some(dst_row) = row
            .checked_mul(dst_stride)
            .and_then(|start| dst.get_mut(start..start.checked_add(row_bytes)?))
        else {
            return false;
        };
        dst_row.copy_from_slice(src_row);
    }
    true
}
