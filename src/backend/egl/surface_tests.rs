// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the EGL surface on pbuffers
//!
//! A pbuffer is a surface in memory, with no window system behind it, so these run on the EGL devices of the
//! machine as they are (see `real_tests`).

use super::*;
use crate::backend::egl::context::{GlAttributes, PixelFormatRequirements};
use crate::backend::egl::display::{DamageSupport, PixelFormat};
use crate::backend::egl::native::{EGLNativeDisplay, EGLNativeSurface, EGLPlatform};
use crate::utils::{Physical, Rectangle};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A device asked for surfaces in memory
struct PbufferDevice(EGLDevice);

impl EGLNativeDisplay for PbufferDevice {
    fn supported_platforms(&self) -> Vec<EGLPlatform<'_>> {
        self.0.supported_platforms()
    }

    fn surface_type(&self) -> ffi::EGLint {
        ffi::egl::PBUFFER_BIT as ffi::EGLint
    }

    fn identifier(&self) -> Option<String> {
        self.0.identifier()
    }
}

/// A pbuffer that says how it was asked to behave
pub(super) struct Pbuffer {
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) recreate: bool,
    pub(super) swaps: Arc<AtomicUsize>,
    pub(super) created: Arc<AtomicUsize>,
    pub(super) swap_results: Arc<Mutex<Vec<bool>>>,
    pub(super) resized: Arc<AtomicU32>,
}

impl Pbuffer {
    pub(super) fn new(width: i32, height: i32) -> Self {
        Pbuffer {
            width,
            height,
            recreate: false,
            swaps: Default::default(),
            created: Default::default(),
            swap_results: Default::default(),
            resized: Default::default(),
        }
    }
}

// SAFETY: the surface made is a pbuffer of the config the caller gives, which is the contract of `create`.
unsafe impl EGLNativeSurface for Pbuffer {
    unsafe fn create(
        &self,
        display: &Arc<EGLDisplayHandle>,
        config_id: ffi::egl::types::EGLConfig,
    ) -> Result<*const c_void, EGLError> {
        self.created.fetch_add(1, Ordering::SeqCst);
        let attributes = [
            ffi::egl::WIDTH as i32,
            self.width,
            ffi::egl::HEIGHT as i32,
            self.height,
            ffi::egl::NONE as i32,
        ];
        wrap_egl_call_ptr(|| unsafe {
            ffi::egl::CreatePbufferSurface(display.handle, config_id, attributes.as_ptr())
        })
    }

    fn needs_recreation(&self) -> bool {
        self.recreate
    }

    fn resize(&self, width: i32, height: i32, dx: i32, dy: i32) -> bool {
        self.resized.fetch_add(1, Ordering::SeqCst);
        (width, height, dx, dy) == (10, 20, 1, 2)
    }

    fn swap_buffers(
        &self,
        _display: &Arc<EGLDisplayHandle>,
        _surface: ffi::egl::types::EGLSurface,
        _damage: Option<&mut [Rectangle<i32, Physical>]>,
        _damage_impl: DamageSupport,
    ) -> Result<(), SwapBuffersError> {
        // a pbuffer has nothing to swap: what is tested is what the surface does with the answer
        self.swaps.fetch_add(1, Ordering::SeqCst);
        if self.swap_results.lock().unwrap().pop() == Some(false) {
            return Err(SwapBuffersError::EGLSwapBuffers(EGLError::BadSurface));
        }
        Ok(())
    }
}

pub(super) struct Setup {
    pub(super) display: EGLDisplay,
    pub(super) context: EGLContext,
    pub(super) format: PixelFormat,
    pub(super) config: ffi::egl::types::EGLConfig,
}

pub(super) fn setups() -> Vec<Setup> {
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
    EGLDevice::enumerate()
        .map(Iterator::collect::<Vec<_>>)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|device| {
            // SAFETY: as in `real_tests::displays`
            let display = unsafe { EGLDisplay::new(PbufferDevice(device)) }.ok()?;
            let (format, config) = display.choose_config(attributes, requirements).ok()?;
            let context = EGLContext::new_with_config(&display, attributes, requirements).ok()?;
            Some(Setup {
                display,
                context,
                format,
                config,
            })
        })
        .collect()
}

pub(super) fn surface(setup: &Setup, native: Pbuffer) -> Option<EGLSurface> {
    // SAFETY: the config comes from the display of the surface
    unsafe { EGLSurface::new(&setup.display, setup.format, setup.config, native) }.ok()
}

#[test]
fn a_surface_says_its_size_format_and_config() {
    for setup in setups() {
        let Some(surface) = surface(&setup, Pbuffer::new(64, 32)) else {
            continue;
        };

        assert_eq!(surface.get_size(), Some((64, 32).into()));
        assert_eq!(surface.config_id(), setup.config);
        assert_eq!(surface.pixel_format(), setup.format);
        assert!(!surface.get_surface_handle().is_null());
        assert!(format!("{surface:?}").contains("EGLSurface"));
    }
}

#[test]
fn the_buffer_age_is_the_one_the_driver_gives_or_nothing() {
    for setup in setups() {
        let Some(surface) = surface(&setup, Pbuffer::new(8, 8)) else {
            continue;
        };

        assert!(matches!(surface.buffer_age(), None | Some(0)));
    }
}

#[test]
fn a_surface_is_current_when_it_is_both_the_one_drawn_and_the_one_read() {
    for setup in setups() {
        let (Some(first), Some(second)) = (
            surface(&setup, Pbuffer::new(8, 8)),
            surface(&setup, Pbuffer::new(8, 8)),
        ) else {
            continue;
        };
        assert!(!first.is_current());

        // SAFETY: the context is unbound again below, in the same thread.
        unsafe { setup.context.make_current_with_surface(&first) }.expect("current");
        assert!(first.is_current());
        assert!(!second.is_current());

        // SAFETY: as above
        unsafe {
            setup
                .context
                .make_current_with_draw_and_read_surface(&first, &second)
        }
        .expect("current");
        assert!(!first.is_current());
        assert!(!second.is_current());
        setup.context.unbind().unwrap();
    }
}
