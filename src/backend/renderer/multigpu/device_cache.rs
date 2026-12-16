// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The texture caches of a device and the shared dma framebuffer

use super::*;

/// Invalidate a single device's caches, logging a failure against the node it happened on.
///
/// Callers keep only the first error, so the log is what identifies any device failing after it.
pub(super) fn invalidate_device_caches<D: ApiDevice>(
    device: &mut D,
) -> Result<(), <D::Renderer as RendererSuper>::Error> {
    let node = *device.node();
    device
        .renderer_mut()
        .invalidate_caches()
        .inspect_err(|err| warn!("Error invalidating caches of {}: {}", node, err))
}

/// Clean up a single device's texture cache, logging a failure against the node it happened on.
///
/// See [`invalidate_device_caches`] for why the error is logged as well as returned.
pub(super) fn cleanup_device_texture_cache<D: ApiDevice>(
    device: &mut D,
) -> Result<(), <D::Renderer as RendererSuper>::Error> {
    let node = *device.node();
    device
        .renderer_mut()
        .cleanup_texture_cache()
        .inspect_err(|err| warn!("Error cleaning up texture cache of {}: {}", node, err))
}

pub(super) fn create_shared_dma_framebuffer<R, T: GraphicsApi>(
    buffer_size: Size<i32, BufferCoords>,
    src: &mut R::Device,
    target: &mut TargetData<'_, T>,
) -> Result<Dmabuf, Error<R, T>>
where
    R: GraphicsApi + 'static,
    R::Error: 'static,
    T::Error: 'static,
    <R::Device as ApiDevice>::Renderer: Bind<Dmabuf> + ExportMem + ImportDma + ImportMem,
    <T::Device as ApiDevice>::Renderer: ImportDma + ImportMem,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
{
    if !target.device.can_do_cross_device_imports() || !src.should_do_cross_device_exports() {
        return Err(Error::ImportFailed);
    }

    let target_formats = ImportDma::dmabuf_formats(target.device.renderer())
        .iter()
        .filter(|format| format.code == target.format)
        .copied()
        .collect::<FormatSet>();
    let render_formats = Bind::<Dmabuf>::supported_formats(src.renderer()).unwrap_or_default();
    let formats = target_formats.intersection(&render_formats);
    let target_modifiers = formats
        .map(|format| format.modifier)
        .filter(|modifier| *modifier != Modifier::Invalid)
        .collect::<Vec<_>>();

    if target_modifiers.is_empty() {
        return Err(Error::ImportFailed);
    }

    info!(
        "Found dma-copy set for {:?} <-> {:?}: {:?}@{:?}",
        src.node(),
        target.device.node(),
        target.format,
        target_modifiers,
    );

    let mut dmabuf = src
        .allocator()
        .create_buffer(
            buffer_size.w as u32,
            buffer_size.h as u32,
            target.format,
            &target_modifiers,
        )
        .map_err(Error::AllocatorError)?;

    // verify we can bind on src and import on target

    src.renderer_mut().bind(&mut dmabuf).map_err(Error::Render)?;

    target
        .device
        .renderer_mut()
        .import_dmabuf(&dmabuf, Some(&[Rectangle::from_size(buffer_size)]))
        .map_err(Error::Target)?;

    Ok(dmabuf)
}
