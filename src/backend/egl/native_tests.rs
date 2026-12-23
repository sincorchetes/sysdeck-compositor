// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of what the native displays and surfaces say about themselves, and of the errors of EGL

use super::*;
use crate::backend::egl::native::{EGLNativeDisplay, EGLPlatform, EGLSurfacelessDisplay};

/// A native display that has only what the trait asks of it
struct Bare;

impl EGLNativeDisplay for Bare {
    fn supported_platforms(&self) -> Vec<EGLPlatform<'_>> {
        Vec::new()
    }
}

#[test]
fn a_native_display_has_window_surfaces_and_no_name_unless_it_says_otherwise() {
    assert_eq!(Bare.surface_type(), ffi::egl::WINDOW_BIT as ffi::EGLint);
    assert_eq!(Bare.identifier(), None);
}

#[test]
fn a_device_asks_for_streams_and_is_named_by_its_node() {
    for device in EGLDevice::enumerate()
        .map(Iterator::collect::<Vec<_>>)
        .unwrap_or_default()
    {
        let node = device
            .render_device_path()
            .ok()
            .or_else(|| device.drm_device_path().ok())
            .map(|path| path.to_string_lossy().into_owned());

        assert_eq!(device.surface_type(), ffi::egl::STREAM_BIT_KHR as ffi::EGLint);
        assert_eq!(device.identifier(), node);
        assert!(node.as_deref().is_none_or(|node| !node.is_empty()));
        let platforms = device.supported_platforms();
        assert_eq!(platforms.len(), 1);
        let described = format!("{platforms:?}");
        assert!(
            described.contains("EGLPlatform") && described.contains("PLATFORM_DEVICE_EXT"),
            "{described}"
        );
    }
}

#[test]
fn the_surfaceless_display_offers_its_platform() {
    let platforms = EGLSurfacelessDisplay.supported_platforms();

    assert_eq!(platforms.len(), 1);
    assert!(
        format!("{platforms:?}").contains("surfaceless") || format!("{platforms:?}").contains("SURFACELESS")
    );
    assert_eq!(
        EGLSurfacelessDisplay.surface_type(),
        ffi::egl::WINDOW_BIT as ffi::EGLint
    );
    assert_eq!(EGLSurfacelessDisplay.identifier(), None);
}

#[cfg(feature = "backend_gbm")]
#[test]
fn a_gbm_device_offers_both_gbm_platforms_and_is_named_by_its_path() {
    use crate::backend::allocator::gbm::GbmDevice;
    for minor in 128..192 {
        let path = format!("/dev/dri/renderD{minor}");
        let Ok(file) = std::fs::OpenOptions::new().read(true).write(true).open(&path) else {
            continue;
        };
        let Ok(device) = GbmDevice::new(file) else {
            continue;
        };

        let platforms = device.supported_platforms();

        assert_eq!(platforms.len(), 2);
        assert_eq!(device.identifier(), Some(path));
    }
}

#[test]
fn what_a_device_says_it_supports_has_no_empty_name() {
    for device in EGLDevice::enumerate()
        .map(Iterator::collect::<Vec<_>>)
        .unwrap_or_default()
    {
        assert!(
            device.extensions().iter().all(|name| name.starts_with("EGL_")),
            "{:?}",
            device.extensions()
        );
    }
}

#[test]
fn the_error_of_a_missing_extension_names_them() {
    let error = EglExtensionNotSupportedError(&["EGL_FOO", "EGL_BAR"]);

    let text = error.to_string();

    assert!(text.contains("EGL_FOO") && text.contains("EGL_BAR"), "{text}");
}

#[test]
fn a_failed_call_gives_the_error_egl_set() {
    ffi::make_sure_egl_is_loaded().expect("EGL");
    // SAFETY: a null display is not one, which is what is wanted: EGL answers with an error.
    let result = wrap_egl_call_bool(|| unsafe { ffi::egl::SwapBuffers(std::ptr::null(), std::ptr::null()) });

    assert!(
        matches!(
            result,
            Err(EGLError::BadDisplay | EGLError::NotInitialized | EGLError::BadSurface)
        ),
        "{result:?}"
    );
}
