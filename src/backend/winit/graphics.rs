// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The graphics backend of the winit window

use super::*;

/// Window with an active EGL Context created by `winit`.
#[derive(Debug)]
pub struct WinitGraphicsBackend<R> {
    pub(super) renderer: R,
    // The display isn't used past this point but must be kept alive.
    pub(super) _display: EGLDisplay,
    pub(super) egl_surface: EGLSurface,
    pub(super) window: Arc<dyn WinitWindow>,
    pub(super) damage_tracking: bool,
    pub(super) bind_size: Option<Size<i32, Physical>>,
    pub(super) span: tracing::Span,
}

impl<R> WinitGraphicsBackend<R>
where
    R: Bind<EGLSurface>,
    crate::backend::SwapBuffersError: From<R::Error>,
{
    pub(super) fn new_with_gl_attr(
        window: Arc<dyn winit::window::Window>,
        span: &tracing::Span,
        gl_attributes: GlAttributes,
    ) -> Result<Self, Error>
    where
        R: From<GlesRenderer>,
    {
        let (display, context, surface) = {
            let display = unsafe { EGLDisplay::new(window.clone())? };

            let context =
                EGLContext::new_with_config(&display, gl_attributes, PixelFormatRequirements::_10_bit())
                    .or_else(|_| {
                        EGLContext::new_with_config(
                            &display,
                            gl_attributes,
                            PixelFormatRequirements::_8_bit(),
                        )
                    })?;

            let surface = match window.window_handle().map(|handle| handle.as_raw()) {
                Ok(RawWindowHandle::Wayland(handle)) => {
                    debug!("Winit backend: Wayland");
                    let size = window.surface_size();
                    let surface = unsafe {
                        wegl::WlEglSurface::new_from_raw(
                            handle.surface.as_ptr() as *mut _,
                            size.width as i32,
                            size.height as i32,
                        )
                    }
                    .map_err(|err| Error::Surface(err.into()))?;
                    unsafe {
                        EGLSurface::new(
                            &display,
                            context.pixel_format().ok_or(Error::NotSupported)?,
                            context.config_id(),
                            surface,
                        )
                        .map_err(EGLError::CreationFailed)?
                    }
                }
                _ => return Err(Error::NotSupported),
            };

            let _ = context.unbind();
            (display, context, surface)
        };

        let renderer = unsafe { GlesRenderer::new(context)?.into() };
        let damage_tracking = display.supports_damage();

        Ok(WinitGraphicsBackend {
            window: window.clone(),
            span: span.clone(),
            _display: display,
            egl_surface: surface,
            damage_tracking,
            bind_size: None,
            renderer,
        })
    }

    /// Window size of the underlying window
    pub fn window_size(&self) -> Size<i32, Physical> {
        let (w, h): (i32, i32) = self.window.surface_size().into();
        (w, h).into()
    }

    /// Scale factor of the underlying window.
    pub fn scale_factor(&self) -> f64 {
        self.window.scale_factor()
    }

    /// Reference to the underlying window
    pub fn window(&self) -> &dyn WinitWindow {
        &*self.window
    }

    /// Access the underlying renderer
    pub fn renderer(&mut self) -> &mut R {
        &mut self.renderer
    }

    /// Bind the underlying window to the underlying renderer.
    #[instrument(level = "trace", parent = &self.span, skip(self))]
    #[profiling::function]
    pub fn bind(&mut self) -> Result<(&mut R, R::Framebuffer<'_>), crate::backend::SwapBuffersError> {
        // NOTE: we must resize before making the current context current, otherwise the back
        // buffer will be latched. Some nvidia drivers may not like it, but a lot of wayland
        // software does the order that way due to mesa latching back buffer on each
        // `make_current`.
        let window_size = self.window_size();
        if Some(window_size) != self.bind_size {
            self.egl_surface.resize(window_size.w, window_size.h, 0, 0);
        }
        self.bind_size = Some(window_size);

        let fb = self.renderer.bind(&mut self.egl_surface)?;

        Ok((&mut self.renderer, fb))
    }

    /// Retrieve the underlying `EGLSurface` for advanced operations
    ///
    /// **Note:** Don't carelessly use this to manually bind the renderer to the surface,
    /// `WinitGraphicsBackend::bind` transparently handles window resizes for you.
    pub fn egl_surface(&self) -> &EGLSurface {
        &self.egl_surface
    }

    /// Retrieve the buffer age of the current backbuffer of the window.
    ///
    /// This will only return a meaningful value, if this `WinitGraphicsBackend`
    /// is currently bound (by previously calling [`WinitGraphicsBackend::bind`]).
    ///
    /// Otherwise and on error this function returns `None`.
    /// If you are using this value actively e.g. for damage-tracking you should
    /// likely interpret an error just as if "0" was returned.
    #[instrument(level = "trace", parent = &self.span, skip(self))]
    pub fn buffer_age(&self) -> Option<usize> {
        if self.damage_tracking {
            self.egl_surface.buffer_age().map(|x| x as usize)
        } else {
            Some(0)
        }
    }

    /// Submits the back buffer to the window by swapping, requires the window to be previously
    /// bound (see [`WinitGraphicsBackend::bind`]).
    #[instrument(level = "trace", parent = &self.span, skip(self))]
    #[profiling::function]
    pub fn submit(
        &mut self,
        damage: Option<&[Rectangle<i32, Physical>]>,
    ) -> Result<(), crate::backend::SwapBuffersError> {
        let mut damage = match damage {
            Some(damage) if self.damage_tracking && !damage.is_empty() => {
                let Some(bind_size) = self.bind_size else {
                    return Err(crate::backend::SwapBuffersError::TemporaryFailure(
                        "submitting without ever binding the renderer".into(),
                    ));
                };
                let damage = damage
                    .iter()
                    .map(|rect| {
                        Rectangle::new(
                            (rect.loc.x, bind_size.h - rect.loc.y - rect.size.h).into(),
                            rect.size,
                        )
                    })
                    .collect::<Vec<_>>();
                Some(damage)
            }
            _ => None,
        };

        // Request frame callback.
        self.window.pre_present_notify();
        self.egl_surface.swap_buffers(damage.as_deref_mut())?;
        Ok(())
    }
}
