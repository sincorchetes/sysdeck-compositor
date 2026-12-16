// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Importing a texture from another GPU

use super::*;

pub(super) fn import_on_src_node<'a, R, T>(
    dmabuf: &Dmabuf,
    damage: Option<&[Rectangle<i32, BufferCoords>]>,
    texture: &mut MultiTexture,
    render: &mut R::Device,
    mut target: Option<&mut &mut T::Device>,
    mut others: impl Iterator<Item = &'a mut R::Device>,
) -> Result<DrmNode, Error<R, T>>
where
    R: GraphicsApi + 'static,
    <R as GraphicsApi>::Device: 'a,
    <<R as GraphicsApi>::Device as ApiDevice>::Renderer: Renderer + ImportDma,
    <<<R as GraphicsApi>::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
    T: GraphicsApi + 'static,
    <<T as GraphicsApi>::Device as ApiDevice>::Renderer: Renderer + ImportDma,
    <<<T as GraphicsApi>::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
{
    match dmabuf.node() {
        Some(node) => {
            if node == *render.node() {
                let renderer = render.renderer_mut();
                let imported = renderer.import_dmabuf(dmabuf, damage).map_err(Error::Render)?;
                texture.insert_texture::<R>(&renderer.context_id(), imported);
            } else if target.as_ref().is_some_and(|target| node == *target.node()) {
                let renderer = target.unwrap().renderer_mut();
                let imported = renderer.import_dmabuf(dmabuf, damage).map_err(Error::Target)?;
                texture.insert_texture::<T>(&renderer.context_id(), imported);
            } else if let Some(other) = others.find(|other| node == *(other.node())) {
                let renderer = other.renderer_mut();
                let imported = renderer.import_dmabuf(dmabuf, damage).map_err(Error::Render)?;
                texture.insert_texture::<R>(&renderer.context_id(), imported);
            } else {
                return Err(Error::DeviceMissing);
            };

            Ok(node)
        }
        None => {
            // try them all
            let node = if let Some(imported) = render
                .can_do_cross_device_imports()
                .then(|| {
                    render
                        .renderer_mut()
                        .import_dmabuf(dmabuf, damage)
                        .inspect_err(|err| {
                            debug!(?err, "failed to import dmabuf on render node {0}", render.node())
                        })
                        .ok()
                })
                .flatten()
            {
                texture.insert_texture::<R>(&render.renderer().context_id(), imported);
                *render.node()
            } else if let Some(imported) = target.as_mut().and_then(|target| {
                target
                    .can_do_cross_device_imports()
                    .then(|| {
                        target
                            .renderer_mut()
                            .import_dmabuf(dmabuf, damage)
                            .inspect_err(|err| {
                                debug!(?err, "failed to import dmabuf on target node {0}", target.node())
                            })
                            .ok()
                    })
                    .flatten()
            }) {
                let target = target.as_ref().unwrap();
                texture.insert_texture::<T>(&target.renderer().context_id(), imported);
                *target.node()
            } else if let Some((other, imported)) = others.find_map(|other| {
                other
                    .can_do_cross_device_imports()
                    .then(|| {
                        other
                            .renderer_mut()
                            .import_dmabuf(dmabuf, damage)
                            .inspect_err(|err| {
                                debug!(?err, "failed to import dmabuf on other node {0}", other.node())
                            })
                            .ok()
                            .map(|imported| (other, imported))
                    })
                    .flatten()
            }) {
                texture.insert_texture::<R>(&other.renderer().context_id(), imported);
                *other.node()
            } else {
                return Err(Error::DeviceMissing);
            };
            dmabuf.set_node(node);

            Ok(node)
        }
    }
}

pub(super) fn dma_shadow_copy<S, T>(
    src_texture: &<<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId,
    damage: Option<&[Rectangle<i32, BufferCoords>]>,
    slot: &mut Option<(Dmabuf, Box<dyn Any + 'static>, Option<SyncPoint>)>,
    src: &mut S::Device,
    mut target: Option<&mut T::Device>,
    transfer_format: Option<Fourcc>,
) -> Result<(), Error<S, T>>
where
    S: GraphicsApi,
    T: GraphicsApi,
    <S::Device as ApiDevice>::Renderer: Renderer + ImportDma + Bind<Dmabuf>,
    <T::Device as ApiDevice>::Renderer: Renderer + ImportDma,
    <<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
{
    if target
        .as_ref()
        .is_some_and(|target| !target.can_do_cross_device_imports() || !src.should_do_cross_device_exports())
    {
        return Err(Error::ImportFailed);
    }

    let format = src_texture.format().unwrap_or(Fourcc::Abgr8888);

    let ((shadow_buffer, _, existing_sync_point), is_new_buffer) = if slot.is_some() {
        (slot.as_mut().unwrap(), false)
    } else {
        let read_formats = if let Some(target) = target.as_ref() {
            ImportDma::dmabuf_formats(target.renderer())
        } else {
            ImportDma::dmabuf_formats(src.renderer())
        };
        let write_formats = Bind::<Dmabuf>::supported_formats(src.renderer()).ok_or(Error::ImportFailed)?;
        let candidates = read_formats
            .intersection(&write_formats)
            .filter(|f| f.modifier != Modifier::Invalid)
            .copied()
            .collect::<FormatSet>();

        if candidates.indexset().is_empty() {
            return Err(Error::ImportFailed);
        }

        let transfer_format = match transfer_format {
            Some(fmt) if candidates.iter().any(|f| f.code == fmt) => fmt,
            Some(_) => return Err(Error::ImportFailed),
            None => {
                if candidates.iter().any(|f| f.code == format) {
                    format
                } else {
                    let bpp = get_bpp(format).unwrap_or(8);
                    if let Some(f) = candidates
                        .iter()
                        .find(|f| get_bpp(f.code).is_some_and(|val| val == bpp))
                    {
                        f.code
                    } else {
                        candidates
                            .iter()
                            .find(|f| get_bpp(f.code).is_some_and(|val| val == 8))
                            .map(|f| f.code)
                            .ok_or(Error::ImportFailed)?
                    }
                }
            }
        };

        let modifiers = candidates
            .into_iter()
            .filter(|f| f.code == transfer_format)
            .map(|f| f.modifier)
            .collect::<Vec<_>>();

        if modifiers.is_empty() {
            return Err(Error::ImportFailed);
        }

        let shadow_buffer = src
            .allocator()
            .create_buffer(
                src_texture.width(),
                src_texture.height(),
                transfer_format,
                &modifiers,
            )
            .map_err(Error::AllocatorError)?;

        let target_texture = if let Some(target) = target.as_mut() {
            Box::<<<T::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>::new(
                target
                    .renderer_mut()
                    .import_dmabuf(&shadow_buffer, None)
                    .map_err(Error::Target)?,
            ) as Box<dyn Any + 'static>
        } else {
            Box::<<<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>::new(
                src.renderer_mut()
                    .import_dmabuf(&shadow_buffer, None)
                    .map_err(Error::Render)?,
            ) as Box<dyn Any + 'static>
        };
        (slot.insert((shadow_buffer, target_texture, None)), true)
    };

    let src_renderer = src.renderer_mut();
    if let Some(sync) = existing_sync_point.take() {
        if let Err(err) = src_renderer.wait(&sync) {
            debug!(?err, "Unable to wait for existing sync_point, blocking..");
            let _ = sync.wait();
        }
    }
    let mut framebuffer = src_renderer.bind(shadow_buffer).map_err(Error::Render)?;
    let shadow_size = Size::from((src_texture.width() as i32, src_texture.height() as i32));
    let mut frame = src_renderer
        .render(&mut framebuffer, shadow_size, Transform::Normal)
        .map_err(Error::Render)?;

    let damage_slice = [Rectangle::from_size(shadow_size)];
    let damage = unsafe {
        std::mem::transmute::<Option<&[Rectangle<i32, BufferCoords>]>, Option<&[Rectangle<i32, Physical>]>>(
            damage,
        )
    } // TODO: use bytemuck for stuff like this?
    .filter(|_| !is_new_buffer)
    .unwrap_or(&damage_slice);

    frame
        .clear(Color32F::TRANSPARENT, damage)
        .map_err(Error::Render)?;
    frame
        .render_texture_from_to(
            src_texture,
            Rectangle::from_size(src_texture.size()).to_f64(),
            Rectangle::from_size(shadow_size),
            damage,
            &[],
            Transform::Normal,
            1.0,
        )
        .map_err(Error::Render)?;
    *existing_sync_point = Some(frame.finish().map_err(Error::Render)?);

    // shadow buffer contains our copy and is readable by target and the original buffer was never migrated
    Ok(())
}
