// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A renderer for tests that need real GL and no GPU

use super::GlesRenderer;
use crate::backend::egl::{EGLContext, EGLDevice, EGLDisplay};

/// A [`GlesRenderer`] on the software device of EGL (Mesa has one even on a machine with no DRM node), or
/// on the first device that works if there is none; `None` if no device gives one
///
/// It is for the tests of a compositor that draws with this crate, and only exists with the feature
/// `renderer_test`. It is safe: the display and the context are made here, for this renderer alone, so
/// nothing else can have the context current or terminate the display.
pub fn software_renderer() -> Option<GlesRenderer> {
    let mut devices = EGLDevice::enumerate().ok()?.collect::<Vec<_>>();
    devices.sort_by_key(|device| !device.is_software());
    devices.into_iter().find_map(|device| {
        // SAFETY: nothing else in this process asks EGL for this display, so it is not terminated behind
        // our back, and the context made from it below is current nowhere.
        let display = unsafe { EGLDisplay::new(device) }.ok()?;
        let context = EGLContext::new(&display).ok()?;
        // SAFETY: the context was made two lines above and has not been made current in any thread.
        unsafe { GlesRenderer::new(context) }.ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::allocator::Fourcc;
    use crate::backend::renderer::ImportMem;
    use crate::utils::Size;

    #[test]
    fn it_gives_a_renderer_that_imports_a_texture() {
        let mut renderer = software_renderer().expect("Mesa provides the software device");
        let imported = renderer.import_memory(&[0u8; 4], Fourcc::Argb8888, Size::from((1, 1)), false);
        assert!(imported.is_ok());
    }
}
