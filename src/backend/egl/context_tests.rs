// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the contexts and the fences of the EGL devices of the machine (see `real_tests`)

use super::real_tests::{contexts, displays};
use super::*;
use crate::backend::egl::context::{ContextPriority, GlAttributes, PixelFormatRequirements};
use crate::backend::egl::fence::EGLFence;
use std::time::Duration;

#[test]
fn a_context_is_current_only_between_make_current_and_unbind() {
    for context in contexts() {
        assert!(!context.is_current());
        assert!(!context.get_context_handle().is_null());
        assert!(!context.is_shared());

        // SAFETY: the context is unbound again before the end of the test, in the same thread.
        unsafe { context.make_current() }.expect("it can be made current");
        assert!(context.is_current());
        context.unbind().expect("it can be unbound");
        assert!(!context.is_current());
    }
}

#[test]
fn a_context_says_its_display_formats_and_priority() {
    for context in contexts() {
        let display = context.display();

        assert_eq!(
            context.dmabuf_render_formats().indexset(),
            display.dmabuf_render_formats().indexset()
        );
        assert_eq!(
            context.dmabuf_texture_formats().indexset(),
            display.dmabuf_texture_formats().indexset()
        );
        let has_priority = display
            .extensions()
            .iter()
            .any(|name| name == "EGL_IMG_context_priority");
        assert_eq!(context.get_context_priority().is_some(), has_priority);
        context.user_data().insert_if_missing(|| 5u8);
        assert_eq!(context.user_data().get::<u8>(), Some(&5));
    }
}

#[test]
fn a_context_made_with_a_config_has_its_pixel_format() {
    for display in displays() {
        let attributes = GlAttributes {
            version: (2, 0),
            profile: None,
            debug: false,
            vsync: false,
        };
        let requirements = PixelFormatRequirements {
            hardware_accelerated: None,
            color_bits: Some(24),
            float_color_buffer: false,
            alpha_bits: Some(8),
            depth_bits: None,
            stencil_bits: None,
            multisampling: None,
        };
        let Ok(context) = EGLContext::new_with_config(&display, attributes, requirements) else {
            continue;
        };

        let format = context.pixel_format().expect("a format");

        assert!(format.color_bits >= 24 && format.alpha_bits >= 8);
        assert!(!context.config_id().is_null());
    }
}

#[test]
fn a_fence_is_signaled_and_waited_on_the_display_it_was_made_on() {
    let contexts = contexts();
    for context in &contexts {
        let display = context.display();
        if !display
            .extensions()
            .iter()
            .any(|name| name == "EGL_KHR_fence_sync")
        {
            continue;
        }
        // SAFETY: the context is unbound again below, in the same thread.
        unsafe { context.make_current() }.unwrap();
        let fence = EGLFence::create(display).expect("a fence");

        let signaled = fence.client_wait(Some(Duration::from_secs(5)), true);

        assert!(matches!(signaled, Ok(true)), "{signaled:?}");
        assert!(fence.wait(display).is_ok());
        assert_eq!(fence.is_native(), EGLFence::supports_importing(display));
        assert_eq!(
            fence.export().is_ok(),
            fence.is_native(),
            "only a native fence can be exported"
        );
        context.unbind().unwrap();
    }
}

#[test]
fn a_fence_is_not_waited_on_another_display() {
    let contexts = contexts();
    for context in &contexts {
        let display = context.display();
        if !display
            .extensions()
            .iter()
            .any(|name| name == "EGL_KHR_fence_sync")
        {
            continue;
        }
        let Some(other) = displays()
            .into_iter()
            .find(|other| other.get_display_handle().handle != display.get_display_handle().handle)
        else {
            continue;
        };
        // SAFETY: the context is unbound again below, in the same thread.
        unsafe { context.make_current() }.unwrap();
        let fence = EGLFence::create(display).unwrap();

        let result = fence.wait(&other);

        assert!(matches!(result, Err(Error::DisplayNotSupported)));
        context.unbind().unwrap();
    }
}

#[test]
fn a_fence_cannot_be_made_on_a_display_without_fences() {
    for display in displays() {
        let fences = display
            .extensions()
            .iter()
            .any(|name| name == "EGL_KHR_fence_sync");
        let native = display
            .extensions()
            .iter()
            .any(|name| name == "EGL_ANDROID_native_fence_sync");

        assert_eq!(EGLFence::supports_importing(&display), fences && native);
        if !fences {
            assert!(matches!(
                EGLFence::create(&display),
                Err(Error::EglExtensionNotSupported(_))
            ));
        }
        if !(fences && native) {
            let (read, _write) = rustix::pipe::pipe().unwrap();
            assert!(matches!(
                EGLFence::import(&display, read),
                Err(Error::EglExtensionNotSupported(_))
            ));
        }
    }
}

#[test]
fn a_context_asked_for_a_priority_says_the_one_it_got() {
    for display in displays() {
        for priority in [ContextPriority::Low, ContextPriority::Medium] {
            let Ok(context) = EGLContext::new_with_priority(&display, priority) else {
                continue;
            };
            let supported = display
                .extensions()
                .iter()
                .any(|name| name == "EGL_IMG_context_priority");

            assert_eq!(context.get_context_priority(), supported.then_some(priority));
        }
    }
}
