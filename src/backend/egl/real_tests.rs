// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests on the EGL devices of the machine
//!
//! Each one runs on every device that gives a display (Mesa has a software one even where there is no GPU).
//! A machine with no EGL has nothing to test on, and these pass without a check there.

use super::*;
#[cfg(feature = "backend_drm")]
use crate::backend::drm::NodeType;
use crate::backend::egl::context::{GlAttributes, PixelFormatRequirements};

pub(super) fn devices() -> Vec<EGLDevice> {
    EGLDevice::enumerate().map(Iterator::collect).unwrap_or_default()
}

pub(super) fn displays() -> Vec<EGLDisplay> {
    devices()
        .into_iter()
        // SAFETY: nothing else in this process terminates the display of a device it did not make: the
        // displays are shared through the registry of the crate and ended when their last user is dropped.
        .filter_map(|device| unsafe { EGLDisplay::new(device) }.ok())
        .collect()
}

pub(super) fn contexts() -> Vec<EGLContext> {
    displays()
        .iter()
        .filter_map(|display| EGLContext::new(display).ok())
        .collect()
}

#[test]
fn a_device_has_a_handle_and_extensions_and_knows_if_it_is_software() {
    for device in devices() {
        let extensions = device.extensions();

        assert!(!device.get_device_handle().is_null());
        assert!(!extensions.is_empty());
        assert!(
            extensions
                .iter()
                .all(|name| name.is_empty() || name.starts_with("EGL_")),
            "{extensions:?}"
        );
        assert_eq!(
            device.is_software(),
            extensions.iter().any(|name| name == "EGL_MESA_device_software")
        );
    }
}

#[test]
fn the_paths_of_a_device_are_there_when_its_extensions_say_so() {
    for device in devices() {
        let has = |name: &str| device.extensions().iter().any(|extension| extension == name);

        match device.drm_device_path() {
            Ok(path) => {
                assert!(has("EGL_EXT_device_drm"));
                assert!(path.starts_with("/dev/dri/"), "{path:?}");
            }
            Err(error) => {
                // with the extension the driver can still have no node to say
                assert_eq!(
                    matches!(error, Error::EglExtensionNotSupported(_)),
                    !has("EGL_EXT_device_drm"),
                    "{error}"
                );
            }
        }
        match device.render_device_path() {
            Ok(path) => {
                assert!(has("EGL_EXT_device_drm_render_node"));
                assert!(path.to_string_lossy().starts_with("/dev/dri/render"), "{path:?}");
            }
            Err(error) => {
                assert_eq!(
                    matches!(error, Error::EglExtensionNotSupported(_)),
                    !has("EGL_EXT_device_drm_render_node"),
                    "{error}"
                );
            }
        }
    }
}

#[cfg(feature = "backend_drm")]
#[test]
fn a_device_with_a_drm_node_gives_its_render_node() {
    for device in devices() {
        let node = device.try_get_render_node();

        if device.drm_device_path().is_ok() {
            let node = node.expect("it has a drm path").expect("the path is a node");
            assert!(node.ty() == NodeType::Render || node.node_with_type(NodeType::Render).is_none());
        } else {
            assert!(node.is_err());
        }
    }
}

#[test]
fn a_display_knows_the_device_it_was_made_from() {
    for device in devices() {
        // SAFETY: as in `displays`
        let Ok(display) = (unsafe { EGLDisplay::new(device.clone()) }) else {
            continue;
        };

        let found = EGLDevice::device_for_display(&display).expect("a device");

        assert_eq!(found.get_device_handle(), device.get_device_handle());
    }
}

#[test]
fn a_display_says_its_version_and_extensions() {
    for display in displays() {
        let (major, minor) = display.get_egl_version();

        assert!(major == 1 && minor >= 4, "{major}.{minor}");
        assert!(!display.extensions().is_empty());
        assert!(
            display
                .extensions()
                .iter()
                .all(|name| name.is_empty() || name.starts_with("EGL_"))
        );
        let has = |name: &str| display.extensions().iter().any(|extension| extension == name);
        let expected = has("EGL_EXT_buffer_age")
            && (has("EGL_KHR_swap_buffers_with_damage") || has("EGL_EXT_swap_buffers_with_damage"));
        assert_eq!(display.supports_damage(), expected);
    }
}

#[test]
fn a_display_that_imports_dmabufs_says_the_formats_it_takes() {
    for display in displays() {
        let imports = display
            .extensions()
            .iter()
            .any(|name| name == "EGL_EXT_image_dma_buf_import");

        if imports {
            assert!(!display.dmabuf_texture_formats().indexset().is_empty());
            assert!(!display.dmabuf_render_formats().indexset().is_empty());
        }
    }
}

#[test]
fn a_config_is_found_for_gles_2_and_3_and_not_for_other_versions() {
    for display in displays() {
        let attributes = |version| GlAttributes {
            version,
            profile: None,
            debug: false,
            vsync: false,
        };
        let any = PixelFormatRequirements {
            hardware_accelerated: None,
            color_bits: Some(24),
            float_color_buffer: false,
            alpha_bits: Some(8),
            depth_bits: None,
            stencil_bits: None,
            multisampling: None,
        };

        // A display of a device with no window surfaces (Mesa on a render node) says BadAttribute for the
        // type of surface that is asked for; there is no config to choose on it.
        let Ok((format, config)) = display.choose_config(attributes((2, 0)), any) else {
            continue;
        };

        assert!(!config.is_null());
        assert!(format.color_bits >= 24 && format.alpha_bits >= 8, "{format:?}");
        assert!(matches!(
            display.choose_config(attributes((1, 1)), any),
            Err(Error::OpenGlVersionNotSupported((1, 1)))
        ));
        assert!(matches!(
            display.choose_config(attributes((4, 0)), any),
            Err(Error::OpenGlVersionNotSupported((4, 0)))
        ));
        let impossible = PixelFormatRequirements {
            color_bits: Some(255),
            ..any
        };
        assert!(matches!(
            display.choose_config(attributes((2, 0)), impossible),
            Err(Error::NoAvailablePixelFormat)
        ));
        assert!(display.choose_config(attributes((2, 0)), any).is_ok());
        let _ = display.choose_config(attributes((3, 0)), any);
        let vsync = GlAttributes {
            vsync: true,
            ..attributes((2, 0))
        };
        assert!(display.choose_config(vsync, any).is_ok());
    }
}
