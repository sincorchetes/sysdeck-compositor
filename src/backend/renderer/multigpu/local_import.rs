// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Import, export and bind of the local renderer

use super::*;

#[cfg(feature = "wayland_frontend")]
impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> ImportMemWl
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <R::Device as ApiDevice>::Renderer: ImportMemWl,
    // TODO: comment
    R: 'static,
    T: 'static,
    R::Error: 'static,
    T::Error: 'static,
    <R::Device as ApiDevice>::Renderer: ExportMem + ImportDma + ImportMem,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: Clone + Send,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <T::Device as ApiDevice>::Renderer: ImportDma + ImportMem,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn import_shm_buffer(
        &mut self,
        buffer: &wl_buffer::WlBuffer,
        surface: Option<&crate::wayland::compositor::SurfaceData>,
        damage: &[Rectangle<i32, BufferCoords>],
    ) -> Result<Self::TextureId, Self::Error> {
        let shm_texture = self
            .guard
            .as_mut()
            .import_shm_buffer(buffer, surface, damage)
            .map_err(Error::Render)?;
        let (dimensions, format) = shm::with_buffer_contents(buffer, |_, _, data| {
            Ok((
                (data.width, data.height).into(),
                shm::shm_format_to_fourcc(data.format)
                    .map(|code| Format {
                        code,
                        modifier: Modifier::Linear,
                    })
                    .ok_or(Error::ImportFailed)?,
            ))
        })
        .map_err(|_| Error::ImportFailed)??;
        let mut texture = MultiTexture::from_surface(surface, dimensions, format);
        texture.insert_texture::<R>(&self.guard.as_ref().context_id(), shm_texture);
        Ok(texture)
    }

    fn shm_formats(&self) -> Box<dyn Iterator<Item = wl_shm::Format>> {
        ImportMemWl::shm_formats(self.guard.as_ref())
    }
}

impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> ImportMem
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <R::Device as ApiDevice>::Renderer: ImportMem,
    // TODO: comment
    R: 'static,
    T: 'static,
    R::Error: 'static,
    T::Error: 'static,
    <R::Device as ApiDevice>::Renderer: ExportMem + ImportDma + ImportMem,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: Clone + Send,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <T::Device as ApiDevice>::Renderer: ImportDma + ImportMem,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn import_memory(
        &mut self,
        data: &[u8],
        format: Fourcc,
        size: Size<i32, BufferCoords>,
        flipped: bool,
    ) -> Result<<Self as RendererSuper>::TextureId, <Self as RendererSuper>::Error> {
        let mem_texture = self
            .guard
            .as_mut()
            .import_memory(data, format, size, flipped)
            .map_err(Error::Render)?;
        let mut texture = MultiTexture::new(
            size,
            Format {
                code: format,
                modifier: Modifier::Linear,
            },
        );
        texture.insert_texture::<R>(&self.guard.as_ref().context_id(), mem_texture);
        Ok(texture)
    }

    fn update_memory(
        &mut self,
        texture: &<Self as RendererSuper>::TextureId,
        data: &[u8],
        region: Rectangle<i32, BufferCoords>,
    ) -> Result<(), <Self as RendererSuper>::Error> {
        let mem_texture = texture
            .get::<R>(&self.guard.as_ref().context_id())
            .ok_or_else(|| Error::MismatchedDevice(*(unsafe { &*self.render }.node())))?;
        self.guard
            .as_mut()
            .update_memory(&mem_texture, data, region)
            .map_err(Error::Render)
    }

    fn mem_formats(&self) -> Box<dyn Iterator<Item = Fourcc>> {
        ImportMem::mem_formats(self.guard.as_ref())
    }
}

#[cfg(feature = "wayland_frontend")]
impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> ImportDmaWl
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <R::Device as ApiDevice>::Renderer: Bind<Dmabuf>,
    <T::Device as ApiDevice>::Renderer: ExportMem + Bind<Dmabuf>,
    // TODO: comment
    R: 'static,
    T: 'static,
    R::Error: 'static,
    T::Error: 'static,
    <R::Device as ApiDevice>::Renderer: ExportMem + ImportDma + ImportMem,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: Clone + Send,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <T::Device as ApiDevice>::Renderer: ImportDma + ImportMem,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn import_dma_buffer(
        &mut self,
        buffer: &wl_buffer::WlBuffer,
        surface: Option<&crate::wayland::compositor::SurfaceData>,
        damage: &[Rectangle<i32, BufferCoords>],
    ) -> Result<Self::TextureId, Self::Error> {
        let dmabuf = get_dmabuf(buffer).map_err(|_| Error::ImportFailed)?;
        let texture = MultiTexture::from_surface(surface, dmabuf.size(), dmabuf.format());
        let texture_ref = texture.0.clone();
        let res = import_dmabuf_internal::<R, T>(
            unsafe { *self.render },
            self.target.as_mut().map(|x| &mut ***x),
            &mut *self.other_renderers,
            dmabuf,
            texture,
            Some(damage),
        );
        if res.is_ok() {
            if let Some(surface) = surface {
                surface.data_map.insert_if_missing_threadsafe(|| texture_ref);
            }
        }
        res
    }
}

impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> ImportDma
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <R::Device as ApiDevice>::Renderer: Bind<Dmabuf>,
    <T::Device as ApiDevice>::Renderer: ExportMem + Bind<Dmabuf>,
    // TODO: comment
    R: 'static,
    T: 'static,
    R::Error: 'static,
    T::Error: 'static,
    <R::Device as ApiDevice>::Renderer: ExportMem + ImportDma + ImportMem,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: Clone + Send,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <T::Device as ApiDevice>::Renderer: ImportDma + ImportMem,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn import_dmabuf(
        &mut self,
        dmabuf: &Dmabuf,
        damage: Option<&[Rectangle<i32, BufferCoords>]>,
    ) -> Result<Self::TextureId, Self::Error> {
        let texture = MultiTexture::new(dmabuf.size(), dmabuf.format());
        import_dmabuf_internal(
            unsafe { *self.render },
            self.target.as_mut().map(|target| &mut ***target),
            &mut *self.other_renderers,
            dmabuf,
            texture,
            damage,
        )
    }

    fn dmabuf_formats(&self) -> FormatSet {
        ImportDma::dmabuf_formats(self.guard.as_ref())
    }

    fn has_dmabuf_format(&self, format: Format) -> bool {
        ImportDma::has_dmabuf_format(self.guard.as_ref(), format)
    }
}

impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> ExportMem
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <R::Device as ApiDevice>::Renderer: ExportMem,
    // TODO: comment
    R: 'static,
    T: 'static,
    R::Error: 'static,
    T::Error: 'static,
    <R::Device as ApiDevice>::Renderer: ExportMem + ImportDma + ImportMem,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::TextureId: Clone + Send,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <T::Device as ApiDevice>::Renderer: ImportDma + ImportMem,
    <<T::Device as ApiDevice>::Renderer as RendererSuper>::Error: 'static,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    type TextureMapping = <<R::Device as ApiDevice>::Renderer as ExportMem>::TextureMapping;

    fn copy_framebuffer(
        &mut self,
        target: &Self::Framebuffer<'_>,
        region: Rectangle<i32, BufferCoords>,
        format: Fourcc,
    ) -> Result<Self::TextureMapping, Self::Error> {
        // because our `Framebuffer`-type is based on `R`, we cannot get a FramebufferInternal::Target variant, that isn't based on R.
        // in other words the local multirenderer doesn't let you export a non-local framebuffer created from the non-local multirenderer
        // through type bounds anyway.
        let (MultiFramebufferInternal::Render(fb) | MultiFramebufferInternal::Target(fb)) = &target.0;

        self.guard
            .as_mut()
            .copy_framebuffer(fb, region, format)
            .map_err(Error::Render)
    }

    fn copy_texture(
        &mut self,
        texture: &Self::TextureId,
        region: Rectangle<i32, BufferCoords>,
        format: Fourcc,
    ) -> Result<Self::TextureMapping, Self::Error> {
        let tex = texture
            .get::<R>(&self.guard.as_ref().context_id())
            .ok_or_else(|| Error::MismatchedDevice(*unsafe { &*self.render }.node()))?;
        self.guard
            .as_mut()
            .copy_texture(&tex, region, format)
            .map_err(Error::Render)
    }

    fn can_read_texture(&mut self, texture: &Self::TextureId) -> Result<bool, Self::Error> {
        let tex = texture
            .get::<R>(&self.guard.as_ref().context_id())
            .ok_or_else(|| Error::MismatchedDevice(*unsafe { &*self.render }.node()))?;
        self.guard.as_mut().can_read_texture(&tex).map_err(Error::Render)
    }

    fn map_texture<'b>(
        &mut self,
        texture_mapping: &'b Self::TextureMapping,
    ) -> Result<&'b [u8], Self::Error> {
        self.guard
            .as_mut()
            .map_texture(texture_mapping)
            .map_err(Error::Render)
    }
}
