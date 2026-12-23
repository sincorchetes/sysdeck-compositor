// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of what a surface does with a swap, a resize and a context (see `surface_tests`)

use super::surface_tests::{Pbuffer, setups, surface};
use super::*;
use crate::backend::egl::display::DamageSupport;
use crate::backend::egl::native::EGLNativeSurface;
use std::sync::Arc;
use std::sync::atomic::Ordering;

#[test]
fn a_swap_goes_to_the_native_surface_and_keeps_the_surface() {
    for setup in setups() {
        let native = Pbuffer::new(8, 8);
        let (swaps, created) = (native.swaps.clone(), native.created.clone());
        let Some(surface) = surface(&setup, native) else {
            continue;
        };
        let handle = surface.get_surface_handle();

        surface.swap_buffers(None).expect("a swap");
        surface.swap_buffers(Some(&mut [])).expect("a swap with damage");

        assert_eq!(swaps.load(Ordering::SeqCst), 2);
        assert_eq!(
            created.load(Ordering::SeqCst),
            1,
            "nothing asked for a new surface"
        );
        assert_eq!(surface.get_surface_handle(), handle);
    }
}

#[test]
fn a_surface_that_asks_for_it_is_made_again_after_a_swap() {
    for setup in setups() {
        let mut native = Pbuffer::new(8, 8);
        native.recreate = true;
        let created = native.created.clone();
        let Some(surface) = surface(&setup, native) else {
            continue;
        };
        let handle = surface.get_surface_handle();

        surface.swap_buffers(None).expect("the swap is fine");

        assert_eq!(created.load(Ordering::SeqCst), 2);
        assert_ne!(surface.get_surface_handle(), handle);
        assert_eq!(surface.get_size(), Some((8, 8).into()));
    }
}

#[test]
fn a_bad_surface_after_a_swap_is_made_again_and_the_error_is_kept_for_the_caller() {
    for setup in setups() {
        let native = Pbuffer::new(8, 8);
        *native.swap_results.lock().unwrap() = vec![false];
        let created = native.created.clone();
        let Some(surface) = surface(&setup, native) else {
            continue;
        };
        let handle = surface.get_surface_handle();

        let result = surface.swap_buffers(None);

        assert!(matches!(
            result,
            Err(SwapBuffersError::EGLSwapBuffers(EGLError::BadSurface))
        ));
        assert_eq!(created.load(Ordering::SeqCst), 2);
        assert_ne!(surface.get_surface_handle(), handle);
        surface.swap_buffers(None).expect("the new surface swaps");
    }
}

#[test]
fn a_resize_is_asked_to_the_native_surface() {
    for setup in setups() {
        let native = Pbuffer::new(8, 8);
        let resized = native.resized.clone();
        let Some(surface) = surface(&setup, native) else {
            continue;
        };

        assert!(surface.resize(10, 20, 1, 2));
        assert!(!surface.resize(10, 20, 0, 0));
        assert_eq!(resized.load(Ordering::SeqCst), 2);
    }
}

/// A pbuffer that has only what the trait asks of a native surface
struct PlainPbuffer;

// SAFETY: the surface made is a pbuffer of the config the caller gives, which is the contract of `create`.
unsafe impl EGLNativeSurface for PlainPbuffer {
    unsafe fn create(
        &self,
        display: &Arc<EGLDisplayHandle>,
        config_id: ffi::egl::types::EGLConfig,
    ) -> Result<*const c_void, EGLError> {
        let attributes = [
            ffi::egl::WIDTH as i32,
            4,
            ffi::egl::HEIGHT as i32,
            4,
            ffi::egl::NONE as i32,
        ];
        wrap_egl_call_ptr(|| unsafe {
            ffi::egl::CreatePbufferSurface(display.handle, config_id, attributes.as_ptr())
        })
    }
}

#[test]
fn a_native_surface_with_the_defaults_does_not_ask_to_be_made_again_or_resized_and_has_no_name() {
    assert!(!PlainPbuffer.needs_recreation());
    assert!(!PlainPbuffer.resize(1, 1, 0, 0));
    assert_eq!(PlainPbuffer.identifier(), None);
}

#[test]
fn the_default_swap_goes_to_the_driver_and_says_what_it_answered() {
    for setup in setups() {
        // SAFETY: the config comes from the display of the surface
        let Ok(surface) =
            (unsafe { EGLSurface::new(&setup.display, setup.format, setup.config, PlainPbuffer) })
        else {
            continue;
        };

        let result = PlainPbuffer.swap_buffers(
            &setup.display.get_display_handle(),
            surface.get_surface_handle(),
            None,
            DamageSupport::No,
        );

        // the driver does not swap a surface that is not current in the thread
        assert!(
            matches!(result, Err(SwapBuffersError::EGLSwapBuffers(_))),
            "{result:?}"
        );
    }
}

#[test]
fn a_context_is_shared_only_when_it_is_managed_by_someone_else() {
    for setup in setups() {
        assert!(!setup.context.is_shared());
        // SAFETY: the handles are the ones of a context that lives longer than the copy, which is not
        // destroyed with it (it is externally managed).
        let copy = unsafe {
            EGLContext::from_raw(
                **setup.display.get_display_handle(),
                setup.context.config_id(),
                setup.context.get_context_handle(),
            )
        };

        if let Ok(copy) = copy {
            assert!(copy.is_shared());
        }
        assert!(!setup.context.is_shared());
    }
}
