// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tests of the activation of the EGL context

use super::*;
use crate::backend::egl::EGLDisplay;

// Prefer software rendering so the tests can run without a GPU: Mesa offers a software
// device even on a machine with no DRM node.
pub(super) fn test_renderer() -> GlesRenderer {
    let mut devices = EGLDevice::enumerate()
        .expect("EGL device enumeration failed; Mesa provides the software device these tests need")
        .collect::<Vec<_>>();
    devices.sort_by_key(|device| !device.is_software());
    devices
        .into_iter()
        .find_map(|device| {
            let display = unsafe { EGLDisplay::new(device) }.ok()?;
            let context = EGLContext::new(&display).ok()?;
            unsafe { GlesRenderer::new(context) }.ok()
        })
        .expect("no usable EGL device; Mesa provides the software device these tests need")
}

fn drain_and_unbind(renderer: &mut GlesRenderer) {
    renderer.cleanup_texture_cache().unwrap();
    renderer.egl_context().unbind().unwrap();
    assert!(!renderer.egl_context().is_current());
}

#[test]
fn cleanup_texture_cache_leaves_an_idle_context_unbound() {
    let mut renderer = test_renderer();
    drain_and_unbind(&mut renderer);

    renderer.cleanup_texture_cache().unwrap();

    assert!(!renderer.egl_context().is_current());
}

#[test]
fn cleanup_texture_cache_frees_a_dropped_texture_from_an_unbound_context() {
    let mut renderer = test_renderer();
    let texture = renderer
        .import_memory(&[0u8; 4], Fourcc::Argb8888, Size::from((1, 1)), false)
        .unwrap();
    let texture_id = texture.tex_id();
    assert_eq!(unsafe { renderer.gl.IsTexture(texture_id) }, ffi::TRUE);
    drain_and_unbind(&mut renderer);
    drop(texture);

    renderer.cleanup_texture_cache().unwrap();

    unsafe { renderer.egl_context().make_current().unwrap() };
    assert_eq!(unsafe { renderer.gl.IsTexture(texture_id) }, ffi::FALSE);
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, BufferCoord> {
    Rectangle::new((x, y).into(), (w, h).into())
}

#[test]
fn update_memory_wants_the_whole_texture_and_a_region_inside_it() {
    let mut renderer = test_renderer();
    let texture = renderer
        .import_memory(&[0u8; 4 * 4 * 4], Fourcc::Abgr8888, Size::from((4, 4)), false)
        .unwrap();

    // The data of the region alone is not enough, GL reads it as a whole texture.
    assert!(matches!(
        renderer.update_memory(&texture, &[0u8; 2 * 2 * 4], rect(1, 1, 2, 2)),
        Err(GlesError::UnexpectedSize)
    ));
    // A region that sticks out of the texture.
    assert!(matches!(
        renderer.update_memory(&texture, &[0u8; 4 * 4 * 4], rect(3, 3, 2, 2)),
        Err(GlesError::UnexpectedSize)
    ));
    assert!(matches!(
        renderer.update_memory(&texture, &[0u8; 4 * 4 * 4], rect(-1, 0, 2, 2)),
        Err(GlesError::UnexpectedSize)
    ));
    renderer
        .update_memory(&texture, &[0u8; 4 * 4 * 4], rect(1, 1, 2, 2))
        .unwrap();
}

#[test]
fn a_mapping_is_as_long_as_the_format_it_was_copied_in() {
    let mut renderer = test_renderer();
    let size = Size::from((3, 2));
    let formats = [(Fourcc::Abgr8888, 4), (Fourcc::Abgr16161616f, 8)];
    for (format, bytes_per_pixel) in formats {
        // The wider formats need a GLES 3 context; the software device has one.
        let Ok(texture) = Offscreen::<GlesTexture>::create_buffer(&mut renderer, format, size) else {
            assert_ne!(format, Fourcc::Abgr8888, "the 8 bit format has to work");
            eprintln!("skipping {format:?}: this device cannot render to it");
            continue;
        };
        let mapping = renderer
            .copy_texture(&texture, Rectangle::from_size(size), format)
            .unwrap();
        let data = renderer.map_texture(&mapping).unwrap();
        assert_eq!(data.len(), 3 * 2 * bytes_per_pixel, "{format:?}");
    }
}
