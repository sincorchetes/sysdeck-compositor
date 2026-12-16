// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Binding, cleanup and capability queries of the renderer

use super::*;

impl GlesRenderer {
    pub(super) fn bind_texture<'a>(&mut self, texture: &'a GlesTexture) -> Result<GlesTarget<'a>, GlesError> {
        unsafe {
            self.egl.make_current()?;
        }

        let bind = || {
            let mut sync_lock = texture.0.sync.write().unwrap();
            let mut fbo = 0;
            unsafe {
                sync_lock.wait_for_all(&self.gl);
                self.gl.GenFramebuffers(1, &mut fbo as *mut _);
                self.gl.BindFramebuffer(ffi::FRAMEBUFFER, fbo);

                // glFramebufferTexture2D only accepts FRAMEBUFFER on GLES 2.0,
                // READ_FRAMEBUFFER and DRAW_FRAMEBUFFER need GLES 3.0 and higher.
                // FRAMEBUFFER equals DRAW_FRAMEBUFFER on GLES 3.0, so the extra
                // READ attach below keeps the blit read path covered.
                self.gl.FramebufferTexture2D(
                    ffi::FRAMEBUFFER,
                    ffi::COLOR_ATTACHMENT0,
                    ffi::TEXTURE_2D,
                    texture.0.texture,
                    0,
                );

                if self.gl_version >= version::GLES_3_0 {
                    self.gl.FramebufferTexture2D(
                        ffi::READ_FRAMEBUFFER,
                        ffi::COLOR_ATTACHMENT0,
                        ffi::TEXTURE_2D,
                        texture.0.texture,
                        0,
                    );
                }

                let status = self.gl.CheckFramebufferStatus(ffi::FRAMEBUFFER);
                self.gl.BindFramebuffer(ffi::FRAMEBUFFER, 0);

                if status != ffi::FRAMEBUFFER_COMPLETE {
                    self.gl.DeleteFramebuffers(1, &mut fbo as *mut _);
                    return Err(GlesError::FramebufferBindingError);
                }
            }

            Ok(GlesTarget(GlesTargetInternal::Texture {
                texture: texture.clone(),
                sync_lock,
                destruction_callback_sender: self.gles_cleanup().sender.clone(),
                fbo,
            }))
        };

        bind().inspect_err(|_| {
            if let Err(err) = self.unbind() {
                self.span.in_scope(|| warn!(?err, "Failed to unbind on err"));
            }
        })
    }

    #[profiling::function]
    pub(super) fn unbind(&mut self) -> Result<(), GlesError> {
        unsafe {
            self.egl.make_current()?;
        }
        unsafe { self.gl.BindFramebuffer(ffi::FRAMEBUFFER, 0) };
        self.cleanup()?;
        self.egl.unbind()?;
        Ok(())
    }

    pub(super) fn gles_cleanup(&self) -> &GlesCleanup {
        self.egl_context().user_data().get().unwrap()
    }

    #[profiling::function]
    pub(super) fn cleanup(&mut self) -> Result<(), GlesError> {
        self.dmabuf_cache.retain(|entry, _tex| !entry.is_gone());
        self.buffers.retain(|buffer| !buffer.0.dmabuf.is_gone());
        self.gles_cleanup().cleanup(&self.egl, &self.gl)?;
        Ok(())
    }

    /// Returns the supported [`Capabilities`](Capability) of this renderer.
    pub fn capabilities(&self) -> &[Capability] {
        &self.capabilities
    }

    /// Returns whether the underlying EGLContext is known to be a software renderer.
    pub fn is_software(&self) -> bool {
        self.is_software
    }

    pub(super) fn export_sync_point(&self) -> Option<SyncPoint> {
        if self.capabilities.contains(&Capability::ExportFence) {
            if let Ok(fence) = EGLFence::create(self.egl.display()) {
                unsafe {
                    self.gl.Flush();
                }
                return Some(SyncPoint::from(fence));
            }
        }
        None
    }
}
