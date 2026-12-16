// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The queries of an EGL context and its drop

use super::*;

impl EGLContext {
    /// Returns the display which created this context.
    pub fn display(&self) -> &EGLDisplay {
        &self.display
    }

    /// Returns a list of formats for dmabufs that can be rendered to.
    pub fn dmabuf_render_formats(&self) -> &FormatSet {
        self.display.dmabuf_render_formats()
    }

    /// Returns a list of formats for dmabufs that can be used as textures.
    pub fn dmabuf_texture_formats(&self) -> &FormatSet {
        self.display.dmabuf_texture_formats()
    }

    /// Retrieve user_data associated with this context
    pub fn user_data(&self) -> &UserDataMap {
        &self.user_data
    }

    /// Get a raw handle to the underlying context.
    ///
    /// The pointer will become invalid, when this struct is destroyed.
    pub fn get_context_handle(&self) -> ffi::egl::types::EGLContext {
        self.context
    }

    /// Gets the [`ContextPriority`] this EGL context obtained.
    ///
    /// This may may be a higher or lower priority from what was actually
    /// requested during creation; see the [`ContextPriority`] documentation
    /// for more information.
    ///
    /// This will return None if the `EGL_IMG_context_priority` extension
    /// is not supported.
    pub fn get_context_priority(&self) -> Option<ContextPriority> {
        let mut context_priority = ffi::egl::CONTEXT_PRIORITY_MEDIUM_IMG as ffi::egl::types::EGLint;
        let has_context_priority = self
            .display
            .extensions()
            .contains(&"EGL_IMG_context_priority".into());
        has_context_priority.then_some(())?;

        let _ = wrap_egl_call_bool(|| unsafe {
            ffi::egl::QueryContext(
                **self.display.get_display_handle(),
                self.context,
                ffi::egl::CONTEXT_PRIORITY_LEVEL_IMG as ffi::egl::types::EGLint,
                &mut context_priority,
            )
        })
        .ok()?;

        ContextPriority::try_from(context_priority as ffi::egl::types::EGLenum).ok()
    }
}

impl Drop for EGLContext {
    fn drop(&mut self) {
        if !self.externally_managed {
            let _guard = self.span.enter();
            unsafe {
                // We need to ensure the context is unbound, otherwise it egl stalls the destroy call
                // ignore failures at this point
                let _ = self.unbind();
                ffi::egl::DestroyContext(**self.display.get_display_handle(), self.context);
            }
        }
    }
}
