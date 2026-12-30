// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Copying a texture through memory

use super::*;

pub(super) type BoxedTextureMappingAndDamage<S> = (
    Box<<<<S as GraphicsApi>::Device as ApiDevice>::Renderer as ExportMem>::TextureMapping>,
    Rectangle<i32, BufferCoords>,
);

pub(super) type MemTexture<S, T> = (
    Option<Vec<BoxedTextureMappingAndDamage<S>>>,
    Option<Box<<<<T as GraphicsApi>::Device as ApiDevice>::Renderer as RendererSuper>::TextureId>>,
);

/// Clips `damage` to `texture_rect` and merges the rectangles that overlap or touch.
fn merge_damage(
    damage: &[Rectangle<i32, BufferCoords>],
    texture_rect: Rectangle<i32, BufferCoords>,
) -> Vec<Rectangle<i32, BufferCoords>> {
    damage
        .iter()
        .flat_map(|rect| rect.intersection(texture_rect))
        .fold(Vec::new(), |damage, mut rect| {
            // replace with drain_filter, when that becomes stable to reuse the original Vec's memory
            let (overlapping, mut new_damage): (Vec<_>, Vec<_>) = damage
                .into_iter()
                .partition(|other| other.overlaps_or_touches(rect));

            for overlap in overlapping {
                rect = rect.merge(overlap);
            }
            new_damage.push(rect);
            new_damage
        })
}

/// The regions of the target texture to upload: the damage, or the whole texture without one.
fn upload_regions(
    damage: Option<&[Rectangle<i32, BufferCoords>]>,
    texture_rect: Rectangle<i32, BufferCoords>,
) -> Vec<Rectangle<i32, BufferCoords>> {
    match damage {
        Some(damage) => merge_damage(damage, texture_rect),
        None => vec![texture_rect],
    }
}

/// Whether a mapping holds the whole texture. `ImportMem::update_memory` reads its data with the row
/// length of the texture, so a mapping of the damage alone cannot be uploaded.
fn is_whole_texture(
    region: Rectangle<i32, BufferCoords>,
    mapping_size: Size<i32, BufferCoords>,
    texture_rect: Rectangle<i32, BufferCoords>,
) -> bool {
    region == texture_rect && mapping_size == texture_rect.size
}

pub(super) fn mem_copy<S, T>(
    src_texture: &<<S::Device as ApiDevice>::Renderer as RendererSuper>::TextureId,
    damage: Option<&[Rectangle<i32, BufferCoords>]>,
    slot: &mut Option<MemTexture<S, T>>,
    src: &mut S::Device,
    target: &mut T::Device,
) -> Result<(), Error<S, T>>
where
    S: GraphicsApi,
    T: GraphicsApi,
    <S::Device as ApiDevice>::Renderer: Renderer + ExportMem + Bind<Dmabuf>,
    <T::Device as ApiDevice>::Renderer: Renderer + ImportMem,
{
    let format = src_texture
        .format()
        // Check the target device supports the format, if not use 8-bit format
        .filter(|format| target.renderer().mem_formats().any(|fmt| fmt == *format))
        // The GL spec *always* supports this format.
        // TODO: Re-evaluate this, once we support vulkan
        .unwrap_or(Fourcc::Abgr8888);

    let texture_rect = Rectangle::from_size((src_texture.width() as i32, src_texture.height() as i32).into());
    let regions = upload_regions(damage, texture_rect);

    let (mappings, texture) = match slot.as_mut() {
        Some((mappings, texture)) => (mappings.take().unwrap_or_default(), texture.as_mut()),
        None => (Vec::new(), None),
    };
    if texture.is_some() && regions.is_empty() {
        return Ok(());
    }

    let whole_mapping = mappings.into_iter().find(|(mapping, region)| {
        TextureMapping::format(&**mapping) == format
            && is_whole_texture(*region, <dyn TextureMapping>::size(&**mapping), texture_rect)
    });
    let mapping = match whole_mapping {
        Some((mapping, _)) => mapping,
        None => {
            trace!("Creating mapping for: {:?}", texture_rect);
            Box::new(
                src.renderer_mut()
                    .copy_texture(src_texture, texture_rect, format)
                    .map_err(Error::Render)?,
            )
        }
    };
    let data = src.renderer_mut().map_texture(&mapping).map_err(Error::Render)?;

    match texture {
        Some(texture) => {
            for region in regions {
                trace!(
                    "Updating texture {:?} with mapping at {:?}",
                    texture.size(),
                    region
                );
                target
                    .renderer_mut()
                    .update_memory(texture, data, region)
                    .map_err(Error::Target)?;
            }
        }
        None => {
            trace!("Importing mapping as full buffer {:?}", texture_rect.size);
            let target_texture = target
                .renderer_mut()
                .import_memory(data, format, texture_rect.size, false)
                .map_err(Error::Target)?;
            *slot = Some((None, Some(Box::new(target_texture))));
        }
    }

    Ok(())
}

#[cfg(test)]
#[path = "mem_copy_tests.rs"]
mod tests;
