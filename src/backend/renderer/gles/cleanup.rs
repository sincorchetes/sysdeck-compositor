// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Deferred deletion of GL resources

use super::*;

impl Default for GlesCleanup {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            receiver: Mutex::new(receiver),
            sender,
        }
    }
}

impl GlesCleanup {
    pub(super) fn cleanup(&self, egl: &EGLContext, gl: &ffi::Gles2) -> Result<(), MakeCurrentError> {
        let receiver = match self.receiver.try_lock() {
            Ok(receiver) => receiver,
            Err(TryLockError::Poisoned(err)) => {
                self.receiver.clear_poison();
                err.into_inner()
            }
            Err(TryLockError::WouldBlock) => {
                // Another thread is running `cleanup`, so just return
                return Ok(());
            }
        };
        let Ok(first) = receiver.try_recv() else {
            return Ok(());
        };
        // Only activate the context once there is something to destroy: activating an idle
        // GPU's context wakes it from runtime suspend.
        if !egl.is_current() {
            if let Err(err) = unsafe { egl.make_current() } {
                let _ = self.sender.send(first);
                return Err(err);
            }
        }
        for resource in std::iter::once(first).chain(receiver.try_iter()) {
            match resource {
                CleanupResource::Texture(texture) => unsafe {
                    gl.DeleteTextures(1, &texture);
                },
                CleanupResource::EGLImage(image) => unsafe {
                    ffi_egl::DestroyImageKHR(**egl.display().get_display_handle(), image);
                },
                CleanupResource::FramebufferObject(fbo) => unsafe {
                    gl.DeleteFramebuffers(1, &fbo);
                },
                CleanupResource::RenderbufferObject(rbo) => unsafe {
                    gl.DeleteRenderbuffers(1, &rbo);
                },
                CleanupResource::Mapping(pbo, mapping) => unsafe {
                    if !mapping.is_null() {
                        gl.BindBuffer(ffi::PIXEL_PACK_BUFFER, pbo);
                        gl.UnmapBuffer(ffi::PIXEL_PACK_BUFFER);
                        gl.BindBuffer(ffi::PIXEL_PACK_BUFFER, 0);
                    }
                    gl.DeleteBuffers(1, &pbo);
                },
                CleanupResource::Program(program) => unsafe {
                    gl.DeleteProgram(program);
                },
                CleanupResource::Sync(sync) => unsafe {
                    gl.DeleteSync(sync);
                },
            }
        }
        Ok(())
    }
}
