// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Changing the mode and restoring the modifiers of the compositors

use super::*;

pub(super) fn use_mode_internal<'a, A, F, U, G, R, E>(
    compositor_list: &mut RwLockWriteGuard<'a, HashMap<crtc::Handle, Mutex<DrmCompositor<A, F, U, G>>>>,
    crtc: &crtc::Handle,
    mode: Mode,
    allocator: &A,
    renderer_formats: &[DrmFormat],
    renderer: &mut R,
    render_elements: &DrmOutputRenderElements<R, E>,
) -> DrmOutputManagerResult<(), A, F, R>
where
    A: Allocator + std::clone::Clone + fmt::Debug,
    <A as Allocator>::Buffer: AsDmabuf,
    <A as Allocator>::Error: Send + Sync + 'static,
    <<A as crate::backend::allocator::Allocator>::Buffer as AsDmabuf>::Error:
        std::marker::Send + std::marker::Sync + 'static,
    F: ExportFramebuffer<<A as Allocator>::Buffer> + std::clone::Clone,
    <F as ExportFramebuffer<<A as Allocator>::Buffer>>::Framebuffer: std::fmt::Debug + Send + Sync + 'static,
    <F as ExportFramebuffer<<A as Allocator>::Buffer>>::Error:
        std::marker::Send + std::marker::Sync + 'static,
    G: AsFd + std::clone::Clone + 'static,
    U: 'static,
    E: RenderElement<R>,
    R: Renderer + Bind<Dmabuf>,
    R::TextureId: Texture + 'static,
    R::Error: Send + Sync + 'static,
{
    let res = compositor_list.get(crtc).unwrap().lock().unwrap().use_mode(mode);

    if let Err(err @ FrameError::DrmError(DrmError::TestFailed(_))) = res.as_ref() {
        tracing::warn!(?crtc, ?err, "failed to set mode, trying to lower bandwidth usage");

        for compositor in compositor_list.values_mut() {
            let compositor = compositor.get_mut().unwrap_or_else(PoisonError::into_inner);
            if let Err(err) = render_elements.submit_composited_frame(&mut *compositor, renderer) {
                if !matches!(err, DrmOutputManagerError::Frame(FrameError::EmptyFrame)) {
                    return Err(err);
                }
            }
        }

        let compositor = compositor_list
            .get_mut(crtc)
            .unwrap()
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        match compositor.use_mode(mode) {
            Ok(_) => {
                if let Err(err) = render_elements.submit_composited_frame(&mut *compositor, renderer) {
                    if !matches!(err, DrmOutputManagerError::Frame(FrameError::EmptyFrame)) {
                        return Err(err);
                    }
                }
            }
            Err(err @ FrameError::DrmError(DrmError::TestFailed(_))) => {
                tracing::warn!(?crtc, ?err, "failed to set mode, trying implicit modifiers");

                let mut failed = None;
                for compositor in compositor_list.values_mut() {
                    let compositor = compositor.get_mut().unwrap_or_else(PoisonError::into_inner);

                    let current_format = compositor.format();
                    if let Err(err) =
                        compositor.set_format(allocator.clone(), current_format, [DrmModifier::Invalid])
                    {
                        tracing::warn!(?err, "failed to set new format");
                        continue;
                    }

                    if let Err(err) = render_elements.submit_composited_frame(&mut *compositor, renderer) {
                        failed = Some(err);
                        break;
                    }
                }
                if let Some(err) = failed {
                    // Do not leave the outputs that were already switched to implicit modifiers.
                    restore_modifiers(
                        compositor_list.values_mut(),
                        allocator,
                        renderer_formats,
                        renderer,
                        render_elements,
                    );
                    return Err(err);
                }

                let compositor = compositor_list
                    .get_mut(crtc)
                    .unwrap()
                    .get_mut()
                    .unwrap_or_else(PoisonError::into_inner);
                match compositor.use_mode(mode) {
                    Ok(_) => render_elements.submit_composited_frame(&mut *compositor, renderer)?,
                    Err(err) => {
                        // try to reset format
                        restore_modifiers(
                            compositor_list.values_mut(),
                            allocator,
                            renderer_formats,
                            renderer,
                            render_elements,
                        );

                        return Err(DrmOutputManagerError::Frame(err));
                    }
                }
            }
            Err(err) => return Err(DrmOutputManagerError::Frame(err)),
        };
    }

    Ok(())
}

/// Puts the modifiers of the given outputs back to the ones the renderer offers, after a try with
/// implicit modifiers that did not work out.
///
/// Best effort: a failure is logged and the next output is tried, so that one output that does not
/// take its modifiers back does not leave the others on implicit ones.
pub(super) fn restore_modifiers<'a, A, F, U, G, R, E>(
    compositors: impl IntoIterator<Item = &'a mut Mutex<DrmCompositor<A, F, U, G>>>,
    allocator: &A,
    renderer_formats: &[DrmFormat],
    renderer: &mut R,
    render_elements: &DrmOutputRenderElements<R, E>,
) where
    A: Allocator + std::clone::Clone + fmt::Debug + 'a,
    <A as Allocator>::Buffer: AsDmabuf,
    <A as Allocator>::Error: Send + Sync + 'static,
    <<A as crate::backend::allocator::Allocator>::Buffer as AsDmabuf>::Error:
        std::marker::Send + std::marker::Sync + 'static,
    F: ExportFramebuffer<<A as Allocator>::Buffer> + std::clone::Clone + 'a,
    <F as ExportFramebuffer<<A as Allocator>::Buffer>>::Framebuffer: std::fmt::Debug + Send + Sync + 'static,
    <F as ExportFramebuffer<<A as Allocator>::Buffer>>::Error:
        std::marker::Send + std::marker::Sync + 'static,
    G: AsFd + std::clone::Clone + 'static,
    U: 'static + 'a,
    E: RenderElement<R>,
    R: Renderer + Bind<Dmabuf>,
    R::TextureId: Texture + 'static,
    R::Error: Send + Sync + 'static,
{
    for compositor in compositors {
        let compositor = compositor.get_mut().unwrap_or_else(PoisonError::into_inner);

        let current_format = compositor.format();
        if let Err(err) = compositor.set_format(
            allocator.clone(),
            current_format,
            renderer_formats
                .iter()
                .filter(|f| f.code == current_format)
                .map(|f| f.modifier),
        ) {
            tracing::warn!(?err, "failed to reset format");
            continue;
        }

        if let Err(err) = render_elements.submit_composited_frame(&mut *compositor, renderer) {
            tracing::warn!(?err, "failed to render with the format that was reset");
        }
    }
}
