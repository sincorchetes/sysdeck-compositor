// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

fn extensions(names: &[&str]) -> EGLExtensions {
    EGLExtensions::from_list(names.iter().map(|name| name.to_string()).collect())
}

#[test]
fn no_extension_means_no_feature() {
    let none = extensions(&[]);

    assert!(!none.has_fences && !none.has_native_fences && !none.has_image_base);
    assert!(!none.has_import_dmabuf && !none.has_import_dmabuf_modifiers && !none.has_export_dmabuf);
    assert!(!none.has_extension("EGL_KHR_fence_sync"));
}

#[test]
fn each_extension_turns_on_its_own_feature_only() {
    let only = |name: &str| {
        let found = extensions(&[name]);
        [
            found.has_fences,
            found.has_native_fences,
            found.has_image_base,
            found.has_import_dmabuf,
            found.has_import_dmabuf_modifiers,
            found.has_export_dmabuf,
        ]
    };

    assert_eq!(
        only("EGL_KHR_fence_sync"),
        [true, false, false, false, false, false]
    );
    assert_eq!(
        only("EGL_ANDROID_native_fence_sync"),
        [false, false, false, false, false, false]
    );
    assert_eq!(
        only("EGL_KHR_image_base"),
        [false, false, true, false, false, false]
    );
    assert_eq!(
        only("EGL_EXT_image_dma_buf_import"),
        [false, false, false, true, false, false]
    );
    assert_eq!(
        only("EGL_EXT_image_dma_buf_import_modifiers"),
        [false, false, false, false, true, false]
    );
    assert_eq!(
        only("EGL_MESA_image_dma_buf_export"),
        [false, false, false, false, false, true]
    );
}

#[test]
fn native_fences_need_the_fences_too() {
    let both = extensions(&["EGL_KHR_fence_sync", "EGL_ANDROID_native_fence_sync"]);

    assert!(both.has_fences && both.has_native_fences);
}

#[test]
fn has_extension_matches_the_whole_name() {
    let found = extensions(&["EGL_EXT_buffer_age", "EGL_KHR_image_base"]);

    assert!(found.has_extension("EGL_EXT_buffer_age"));
    assert!(!found.has_extension("EGL_EXT_buffer"));
    assert!(!found.has_extension("EGL_EXT_buffer_age_2"));
    assert!(!found.has_extension("EGL_KHR_fence_sync"));
}

#[test]
fn damage_is_supported_by_either_variant_and_not_without_them() {
    assert!(DamageSupport::KHR.supported());
    assert!(DamageSupport::EXT.supported());
    assert!(!DamageSupport::No.supported());
}
