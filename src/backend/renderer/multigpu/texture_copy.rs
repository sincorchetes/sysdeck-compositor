// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Copying a texture and importing a dmabuf

use super::*;

pub(super) fn texture_copy<S, T>(
    src: &mut S::Device,
    target: &mut T::Device,
    src_texture: &<<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId,
    target_texture: &mut Option<GpuSingleTexture>,
    damage: Option<&[Rectangle<i32, BufferCoords>]>,
) -> Result<(), Error<S, T>>
where
    S: GraphicsApi,
    T: GraphicsApi,
    <S::Device as ApiDevice>::Renderer: Renderer + ImportDma + ExportMem + Bind<Dmabuf>,
    <<S::Device as ApiDevice>::Renderer as ExportMem>::TextureMapping: 'static,
    <T::Device as ApiDevice>::Renderer: Renderer + ImportDma + ImportMem,
    <<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
{
    // we need to reset in a few cases
    if matches!(&target_texture, Some(GpuSingleTexture::Direct(_)))
        || matches!(
            &target_texture,
            Some(GpuSingleTexture::Mem { mappings: Some((node, _)), .. }) if node != src.node()
        )
    {
        *target_texture = None;
    }

    match target_texture.take() {
        Some(GpuSingleTexture::Direct(_)) => unreachable!(),
        Some(GpuSingleTexture::Mem {
            mut external_shadow,
            texture,
            mappings,
        }) => {
            if let Some((dmabuf, texture)) = external_shadow.take() {
                let mut slot = Some((dmabuf, texture, None));
                dma_shadow_copy::<S, S>(src_texture, damage, &mut slot, src, None, None)
                    .map_err(Error::generalize::<T>)?;
                external_shadow = slot.map(|(dmabuf, texture, sync_point)| {
                    if let Some(sync) = sync_point {
                        // ignore interrupt errors
                        src.renderer_mut().wait(&sync).unwrap_or_else(|_| {
                            let _ = sync.wait();
                        });
                    }
                    (dmabuf, texture)
                });
            }

            let mut slot = Some((
                mappings.map(|(_, mappings)| mappings.into_iter().map(|(damage, mapping)|
                    (mapping.downcast::<<<S::Device as ApiDevice>::Renderer as ExportMem>::TextureMapping>().unwrap(), damage)
                ).collect::<Vec<_>>()),
                texture.map(|texture| texture.downcast::<<<T::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>().unwrap())
            ));

            let src_texture = external_shadow
                .as_ref()
                .map(|(_, texture)| {
                    texture
                        .downcast_ref::<<<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>()
                        .unwrap()
                })
                .unwrap_or(src_texture);
            let res = mem_copy::<S, T>(src_texture, damage, &mut slot, src, target);
            *target_texture = slot.map(|(mappings, texture)| GpuSingleTexture::Mem {
                external_shadow,
                texture: texture.map(|texture| texture as Box<dyn Any + 'static>),
                mappings: mappings.map(|mappings| {
                    (
                        *src.node(),
                        mappings
                            .into_iter()
                            .map(|(mapping, damage)| (damage, mapping as Box<dyn Any + 'static>))
                            .collect(),
                    )
                }),
            });
            res
        }
        Some(GpuSingleTexture::Dma {
            texture,
            dmabuf,
            sync,
        }) => {
            let mut slot = Some((dmabuf, texture, sync));
            let res = dma_shadow_copy::<S, T>(src_texture, damage, &mut slot, src, Some(target), None);
            *target_texture = slot.map(|(dmabuf, texture, sync)| GpuSingleTexture::Dma {
                texture,
                dmabuf,
                sync,
            });
            res
        }
        None => {
            let mut slot = None;
            match dma_shadow_copy::<S, T>(src_texture, damage, &mut slot, src, Some(target), None) {
                Ok(()) => {
                    *target_texture = slot.map(|(dmabuf, texture, sync)| GpuSingleTexture::Dma {
                        texture: texture as Box<dyn Any + 'static>,
                        dmabuf,
                        sync,
                    });
                    Ok(())
                }
                Err(err) => {
                    trace!(?err, "Dma shadow copy failed, falling back to cpu");

                    let mut external_shadow = None;
                    if !ExportMem::can_read_texture(src.renderer_mut(), src_texture).map_err(Error::Render)? {
                        let mut slot = None;
                        dma_shadow_copy::<S, S>(src_texture, damage, &mut slot, src, None, None)
                            .map_err(Error::generalize::<T>)?;
                        external_shadow = slot.map(|(dmabuf, texture, sync_point)| {
                            if let Some(sync) = sync_point {
                                // ignore interrupt errors
                                src.renderer_mut().wait(&sync).unwrap_or_else(|_| {
                                    let _ = sync.wait();
                                });
                            }
                            (dmabuf, texture as Box<dyn Any + 'static>)
                        });
                    };

                    let mut slot = None;
                    let mem_src_texture = external_shadow
                        .as_ref()
                        .map(|(_, texture)| {
                            texture
                                .downcast_ref::<<<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>()
                                .unwrap()
                        })
                        .unwrap_or(src_texture);

                    let res = match mem_copy::<S, T>(mem_src_texture, damage, &mut slot, src, target) {
                        Ok(res) => Ok(res),
                        Err(_) => {
                            let mut dma_slot = None;
                            dma_shadow_copy::<S, S>(
                                src_texture,
                                damage,
                                &mut dma_slot,
                                src,
                                None,
                                Some(Fourcc::Abgr8888),
                            )
                            .map_err(Error::generalize::<T>)?;
                            external_shadow = dma_slot.map(|(dmabuf, texture, sync_point)| {
                                if let Some(sync) = sync_point {
                                    // ignore interrupt errors
                                    src.renderer_mut().wait(&sync).unwrap_or_else(|_| {
                                        let _ = sync.wait();
                                    });
                                }
                                (dmabuf, texture as Box<dyn Any + 'static>)
                            });
                            let src_texture = external_shadow
                                .as_ref()
                                .map(|(_, texture)| {
                                    texture
                                        .downcast_ref::<<<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>()
                                        .unwrap()
                                })
                                .unwrap_or(src_texture);
                            mem_copy::<S, T>(src_texture, damage, &mut slot, src, target)
                        }
                    };

                    *target_texture = slot.map(|(mappings, texture)| GpuSingleTexture::Mem {
                        texture: texture.map(|texture| texture as Box<dyn Any + 'static>),
                        mappings: mappings.map(|mappings| {
                            (
                                *src.node(),
                                mappings
                                    .into_iter()
                                    .map(|(mapping, damage)| (damage, mapping as Box<dyn Any + 'static>))
                                    .collect(),
                            )
                        }),
                        external_shadow,
                    });
                    res
                }
            }
        }
    }
}

pub(super) fn import_dmabuf_internal<R, T>(
    render: &mut R::Device,
    mut target: Option<&mut T::Device>,
    other_renderers: &mut [&mut R::Device],
    dmabuf: &Dmabuf,
    mut texture: MultiTexture,
    damage: Option<&[Rectangle<i32, BufferCoords>]>,
) -> Result<MultiTexture, Error<R, T>>
where
    R: GraphicsApi + 'static,
    <<R as GraphicsApi>::Device as ApiDevice>::Renderer:
        Renderer + ImportDma + ExportMem + ImportMem + Bind<Dmabuf>,
    <<R::Device as ApiDevice>::Renderer as ExportMem>::TextureMapping: 'static,
    <<<R as GraphicsApi>::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
    T: GraphicsApi + 'static,
    <<T as GraphicsApi>::Device as ApiDevice>::Renderer: Renderer + ImportDma + ExportMem + Bind<Dmabuf>,
    <<<T as GraphicsApi>::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: 'static,
{
    let src_node = import_on_src_node::<R, T>(
        dmabuf,
        damage,
        &mut texture,
        render,
        target.as_mut(),
        other_renderers.iter_mut().map(|x| &mut **x),
    )?;

    if src_node == *render.node() {
        // when we are on the same node, we are done
        Ok(texture)
    } else {
        // else we need to copy
        let mut texture_internal = texture.0.lock().unwrap();
        let target_id = render.renderer().context_id().erased();
        let mut target_texture = texture_internal.textures.remove(&target_id);

        let res = if let Some(target) = target.as_mut().filter(|target| src_node == *target.node()) {
            let src_id = target.renderer().context_id().erased();
            let src_texture = match texture_internal.textures.get(&src_id).unwrap() {
                GpuSingleTexture::Direct(tex) => tex
                    .downcast_ref::<<<T::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>()
                    .unwrap(),
                _ => unreachable!(),
            };

            texture_copy::<T, R>(target, render, src_texture, &mut target_texture, damage)
                .map_err(Error::transpose)
        } else if let Some(other) = other_renderers.iter_mut().find(|other| src_node == *other.node()) {
            let src_id = other.renderer().context_id().erased();
            let src_texture = match texture_internal.textures.get(&src_id).unwrap() {
                GpuSingleTexture::Direct(tex) => tex
                    .downcast_ref::<<<R::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>()
                    .unwrap(),
                _ => unreachable!(),
            };

            texture_copy::<R, R>(other, render, src_texture, &mut target_texture, damage)
                .map_err(Error::generalize::<T>)
        } else {
            Err(Error::DeviceMissing)
        };

        if let Some(target_texture) = target_texture.filter(|_| res.is_ok()) {
            texture_internal.textures.insert(target_id, target_texture);
        }

        std::mem::drop(texture_internal);
        res.map(|_| texture)
    }
}
