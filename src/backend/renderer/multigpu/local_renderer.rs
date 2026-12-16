// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The Renderer trait of the local renderer

use super::*;

impl<'a, 'render, 'target, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> RendererSuper
    for LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T>
where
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
    type Error = Error<R, T>;
    type TextureId = MultiTexture;
    type Framebuffer<'newbuffer> = MultiFramebuffer<'newbuffer, R>;
    type Frame<'newframe, 'newbuffer>
        = MultiFrame<'render, 'target, 'newframe, 'newbuffer, R, T>
    where
        'newbuffer: 'newframe,
        Self: 'newframe;
}

impl<'a, 'render, 'target, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> Renderer
    for LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T>
where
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
    fn context_id(&self) -> ContextId<MultiTexture> {
        self.guard.as_ref().context_id().map()
    }

    fn downscale_filter(&mut self, filter: TextureFilter) -> Result<(), Self::Error> {
        self.guard
            .as_mut()
            .downscale_filter(filter)
            .map_err(Error::Render)
    }

    fn upscale_filter(&mut self, filter: TextureFilter) -> Result<(), Self::Error> {
        self.guard.as_mut().upscale_filter(filter).map_err(Error::Render)
    }

    fn set_debug_flags(&mut self, flags: DebugFlags) {
        self.guard.as_mut().set_debug_flags(flags)
    }

    fn debug_flags(&self) -> DebugFlags {
        self.guard.as_ref().debug_flags()
    }

    fn render<'newframe, 'newbuffer>(
        &'newframe mut self,
        framebuffer: &'newframe mut Self::Framebuffer<'newbuffer>,
        size: Size<i32, Physical>,
        dst_transform: Transform,
    ) -> Result<MultiFrame<'render, 'target, 'newframe, 'newbuffer, R, T>, Self::Error>
    where
        'newbuffer: 'newframe,
    {
        let node = unsafe { *(*self.render).node() };
        let (MultiFramebufferInternal::Render(fb) | MultiFramebufferInternal::Target(fb)) =
            &mut framebuffer.0;
        let frame = self
            .guard
            .as_mut()
            .render(fb, size, dst_transform)
            .map_err(Error::Render)?;

        let span = trace_span!(
            parent: &self.span,
            "renderer_local_multi_frame",
        )
        .entered();

        Ok(MultiFrame {
            node,
            frame: Some(frame),
            framebuffer: None,
            target: None,
            render: self.render,
            other_renderers: &mut *self.other_renderers,

            dst_transform,
            size,
            damage: Vec::new(),
            span,
        })
    }

    fn wait(&mut self, sync: &sync::SyncPoint) -> Result<(), Self::Error> {
        self.guard.as_mut().wait(sync).map_err(Error::Render)
    }

    fn cleanup_texture_cache(&mut self) -> Result<(), Self::Error> {
        self.guard.as_mut().cleanup_texture_cache().map_err(Error::Render)
    }

    fn invalidate_caches(&mut self) -> Result<(), Self::Error> {
        self.guard.as_mut().invalidate_caches().map_err(Error::Render)
    }
}

impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi, Target> Offscreen<Target>
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <R::Device as ApiDevice>::Renderer: Offscreen<Target>,
    // TODO comment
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
    fn create_buffer(
        &mut self,
        format: Fourcc,
        size: Size<i32, BufferCoords>,
    ) -> Result<Target, Self::Error> {
        self.guard
            .as_mut()
            .create_buffer(format, size)
            .map_err(Error::Render)
    }
}

impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi, Target> Bind<Target>
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <R::Device as ApiDevice>::Renderer: Bind<Target>,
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
    fn bind<'b>(&mut self, target: &'b mut Target) -> Result<Self::Framebuffer<'b>, Self::Error> {
        self.guard
            .as_mut()
            .bind(target)
            .map(MultiFramebufferInternal::Render)
            .map(MultiFramebuffer)
            .map_err(Error::Render)
    }

    fn supported_formats(&self) -> Option<FormatSet> {
        self.guard.as_ref().supported_formats()
    }
}
