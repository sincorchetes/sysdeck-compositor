// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The guard of the local renderer and the local renderer

use super::*;

impl<'a, 'render, 'target, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi>
    FrameContext<'a, 'frame, 'buffer, LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T>>
    for MultiFrame<'render, 'target, 'frame, 'buffer, R, T>
where
    'frame: 'a,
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
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer> + 'a,
{
    type Guard = LocalRendererGuard<'a, 'render, 'target, 'frame, 'buffer, R, T>;

    fn renderer(&'a mut self) -> Self::Guard {
        let guard = self.frame.as_mut().unwrap().renderer();

        let span = trace_span!(
            parent: &self.span,
            "renderer_local_multi",
        )
        .entered();

        LocalRendererGuard {
            renderer: LocalMultiRenderer {
                guard,
                render: self.render,
                target: self.target.as_mut().map(|data| &mut *data.device),
                other_renderers: &mut *self.other_renderers,
                span,
            },
        }
    }
}

/// Guard type wrapping a [`LocalMultiRenderer`] borrowed from a [`MultiFrame`].
pub struct LocalRendererGuard<'a, 'render, 'target, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi>
where
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    pub(super) renderer: LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T>,
}

impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> fmt::Debug
    for LocalRendererGuard<'a, '_, '_, 'frame, 'buffer, R, T>
where
    'buffer: 'frame,
    <R::Device as ApiDevice>::Renderer: 'frame,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalMultiGuard")
            .field("renderer", &self.renderer)
            .finish()
    }
}

impl<'a, 'render, 'target, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi>
    AsRef<LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T>>
    for LocalRendererGuard<'a, 'render, 'target, 'frame, 'buffer, R, T>
where
    'buffer: 'frame,
    <R::Device as ApiDevice>::Renderer: 'frame,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn as_ref(&self) -> &LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T> {
        &self.renderer
    }
}

impl<'a, 'render, 'target, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi>
    AsMut<LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T>>
    for LocalRendererGuard<'a, 'render, 'target, 'frame, 'buffer, R, T>
where
    'buffer: 'frame,
    <R::Device as ApiDevice>::Renderer: 'frame,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn as_mut(&mut self) -> &mut LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R, T> {
        &mut self.renderer
    }
}

/// Variant of a [`MultiRenderer`], that doesn't render to framebuffer of the target-node,
/// but to framebuffers of the render-node for offscreen rendering via the use of the [`FrameContext`] trait
/// on a [`MultiFrame`].
pub struct LocalMultiRenderer<'a, 'render, 'target, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi>
where
    'buffer: 'frame,
    <R::Device as ApiDevice>::Renderer: 'frame,
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    pub(super) guard:
        <<<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer> as FrameContext<
            'a,
            'frame,
            'buffer,
            <R::Device as ApiDevice>::Renderer,
        >>::Guard,
    pub(super) render: *mut &'render mut R::Device,
    pub(super) target: Option<&'a mut &'target mut T::Device>,
    pub(super) other_renderers: &'a mut [&'render mut R::Device],
    pub(super) span: tracing::span::EnteredSpan,
}

impl<'a, 'frame, 'buffer, R: GraphicsApi, T: GraphicsApi> fmt::Debug
    for LocalMultiRenderer<'a, '_, '_, 'frame, 'buffer, R, T>
where
    <<R::Device as ApiDevice>::Renderer as RendererSuper>::Frame<'frame, 'buffer>:
        FrameContext<'a, 'frame, 'buffer, <R::Device as ApiDevice>::Renderer>,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalMultiRenderer")
            .field("guard", &self.guard)
            .field("render", &self.render)
            .field("target", &self.target)
            .field("other_renderers", &self.other_renderers)
            .finish()
    }
}
