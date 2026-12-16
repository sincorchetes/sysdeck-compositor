// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The multi renderer

use super::*;

/// Renderer, that transparently copies rendering results to another gpu,
/// as well as transparently importing client buffers residing on different gpus.
pub struct MultiRenderer<'render, 'target, R: GraphicsApi, T: GraphicsApi> {
    pub(super) render: &'render mut R::Device,
    pub(super) target: Option<TargetData<'target, T>>,
    pub(super) other_renderers: Vec<&'render mut R::Device>,
    pub(super) span: tracing::Span,
}

impl<R: GraphicsApi, T: GraphicsApi> fmt::Debug for MultiRenderer<'_, '_, R, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MultiRenderer")
            .field("render", &self.render)
            .field("target", &self.target)
            .field("other_renderers", &self.other_renderers)
            .finish()
    }
}

impl<R: GraphicsApi, T: GraphicsApi> AsRef<<R::Device as ApiDevice>::Renderer>
    for MultiRenderer<'_, '_, R, T>
{
    fn as_ref(&self) -> &<R::Device as ApiDevice>::Renderer {
        self.render.renderer()
    }
}

impl<R: GraphicsApi, T: GraphicsApi> AsMut<<R::Device as ApiDevice>::Renderer>
    for MultiRenderer<'_, '_, R, T>
{
    fn as_mut(&mut self) -> &mut <R::Device as ApiDevice>::Renderer {
        self.render.renderer_mut()
    }
}

impl<'render, 'target, R: GraphicsApi, T: GraphicsApi> MultiRenderer<'render, 'target, R, T> {
    /// Converts this renderer into a reference of the target-device's renderer,
    /// if it diverges from the render-device.
    pub fn target_as_ref(&self) -> Option<&<T::Device as ApiDevice>::Renderer> {
        self.target.as_ref().map(|data| data.device.renderer())
    }

    /// Converts this renderer into a mutable reference of the target-device's renderer,
    /// if it diverges from the render-device.
    pub fn target_as_mut(&mut self) -> Option<&mut <T::Device as ApiDevice>::Renderer> {
        self.target.as_mut().map(|data| data.device.renderer_mut())
    }

    /// The devices of the render-api, starting with the render-device.
    pub(super) fn render_devices(&mut self) -> impl Iterator<Item = &mut R::Device> {
        std::iter::once(&mut *self.render).chain(self.other_renderers.iter_mut().map(|dev| &mut **dev))
    }

    /// Converts this `MultiRenderer` into a `single_renderer` for the provided target device.
    ///
    /// Will return the current renderer, if it is already a single-device render.
    pub fn into_target(self) -> MultiRenderer<'target, 'target, T, T> {
        if let Some(target) = self.target {
            MultiRenderer {
                render: target.device,
                target: None,
                other_renderers: Vec::new(),
                span: self.span,
            }
        } else {
            // Safety: We know R == T and thus 'render == 'target, if target is `None`.
            unsafe {
                std::mem::transmute::<
                    MultiRenderer<'render, 'target, R, T>,
                    MultiRenderer<'target, 'target, T, T>,
                >(self)
            }
        }
    }
}
