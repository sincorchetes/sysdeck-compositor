// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Reading pixels back from the [`DummyRenderer`], into zeroed memory of the right size.

use super::{DummyError, DummyFramebuffer, DummyRenderer, DummyTexture};
use crate::{
    backend::{
        allocator::{Fourcc, dmabuf::Dmabuf},
        renderer::{Bind, ExportMem, Texture, TextureMapping},
    },
    utils::{Buffer, Rectangle, Size},
};

const BYTES_PER_PIXEL: usize = 4;

fn byte_len(size: Size<i32, Buffer>) -> Option<usize> {
    let width = usize::try_from(size.w).ok()?;
    let height = usize::try_from(size.h).ok()?;
    width.checked_mul(height)?.checked_mul(BYTES_PER_PIXEL)
}

/// Fails unless `data` holds a whole texture of `size`, at four bytes a pixel.
pub(super) fn require_whole_texture(data: &[u8], size: Size<i32, Buffer>) -> Result<(), DummyError> {
    match byte_len(size) {
        Some(len) if data.len() >= len => Ok(()),
        _ => Err(DummyError::UnexpectedSize),
    }
}

/// The pixels of a region, as [`ExportMem`] of the [`DummyRenderer`] hands them out.
#[derive(Debug)]
pub struct DummyMapping {
    size: Size<i32, Buffer>,
    format: Fourcc,
    data: Vec<u8>,
}

impl DummyMapping {
    fn new(region: Rectangle<i32, Buffer>, format: Fourcc) -> Result<Self, DummyError> {
        let len = byte_len(region.size).ok_or(DummyError::UnexpectedSize)?;
        Ok(DummyMapping {
            size: region.size,
            format,
            data: vec![0; len],
        })
    }
}

impl Texture for DummyMapping {
    fn width(&self) -> u32 {
        self.size.w as u32
    }

    fn height(&self) -> u32 {
        self.size.h as u32
    }

    fn format(&self) -> Option<Fourcc> {
        Some(self.format)
    }
}

impl TextureMapping for DummyMapping {
    fn flipped(&self) -> bool {
        false
    }
}

impl ExportMem for DummyRenderer {
    type TextureMapping = DummyMapping;

    fn copy_framebuffer(
        &mut self,
        _target: &DummyFramebuffer,
        region: Rectangle<i32, Buffer>,
        format: Fourcc,
    ) -> Result<DummyMapping, DummyError> {
        DummyMapping::new(region, format)
    }

    fn copy_texture(
        &mut self,
        _texture: &DummyTexture,
        region: Rectangle<i32, Buffer>,
        format: Fourcc,
    ) -> Result<DummyMapping, DummyError> {
        DummyMapping::new(region, format)
    }

    fn can_read_texture(&mut self, _texture: &DummyTexture) -> Result<bool, DummyError> {
        Ok(true)
    }

    fn map_texture<'a>(&mut self, texture_mapping: &'a DummyMapping) -> Result<&'a [u8], DummyError> {
        Ok(&texture_mapping.data)
    }
}

impl Bind<Dmabuf> for DummyRenderer {
    fn bind(&mut self, _target: &mut Dmabuf) -> Result<DummyFramebuffer, DummyError> {
        Ok(DummyFramebuffer)
    }
}
