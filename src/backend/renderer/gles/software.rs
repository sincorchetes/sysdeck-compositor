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
    let devices = EGLDevice::enumerate().ok()?.collect::<Vec<_>>();
    software_first(devices, EGLDevice::is_software)
        .into_iter()
        .find_map(|device| {
            // SAFETY: nothing else in this process asks EGL for this display, so it is not terminated behind
            // our back, and the context made from it below is current nowhere.
            let display = unsafe { EGLDisplay::new(device) }.ok()?;
            let context = EGLContext::new(&display).ok()?;
            // SAFETY: the context was made two lines above and has not been made current in any thread.
            unsafe { GlesRenderer::new(context) }.ok()
        })
}

/// The devices with the software ones first, each group in the order it came in
fn software_first<T>(mut devices: Vec<T>, is_software: impl Fn(&T) -> bool) -> Vec<T> {
    devices.sort_by_key(|device| !is_software(device));
    devices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::allocator::Fourcc;
    use crate::backend::renderer::ImportMem;
    use crate::utils::Size;

    #[test]
    fn it_puts_the_software_devices_first_and_keeps_the_order_of_each_group() {
        let is_even = |n: &u32| n.is_multiple_of(2);
        assert_eq!(software_first(vec![1, 2, 3, 4], is_even), vec![2, 4, 1, 3]);
        assert_eq!(software_first(vec![1, 3], is_even), vec![1, 3]);
        assert!(software_first(Vec::<u32>::new(), is_even).is_empty());
    }

    #[test]
    fn it_gives_a_renderer_that_imports_a_texture() {
        let mut renderer = software_renderer().expect("Mesa provides the software device");
        let imported = renderer.import_memory(&[0u8; 4], Fourcc::Argb8888, Size::from((1, 1)), false);
        assert!(imported.is_ok());
    }
}
