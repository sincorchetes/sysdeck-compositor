// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use std::ffi::CString;

#[test]
fn every_error_has_its_name() {
    for (error, name) in [
        (egl::SUCCESS, "SUCCESS"),
        (egl::NOT_INITIALIZED, "NOT_INITIALIZED"),
        (egl::BAD_ACCESS, "BAD_ACCESS"),
        (egl::BAD_ALLOC, "BAD_ALLOC"),
        (egl::BAD_ATTRIBUTE, "BAD_ATTRIBUTE"),
        (egl::BAD_CONFIG, "BAD_CONFIG"),
        (egl::BAD_CONTEXT, "BAD_CONTEXT"),
        (egl::BAD_CURRENT_SURFACE, "BAD_CURRENT_SURFACE"),
        (egl::BAD_DISPLAY, "BAD_DISPLAY"),
        (egl::BAD_MATCH, "BAD_MATCH"),
        (egl::BAD_NATIVE_PIXMAP, "BAD_NATIVE_PIXMAP"),
        (egl::BAD_NATIVE_WINDOW, "BAD_NATIVE_WINDOW"),
        (egl::BAD_PARAMETER, "BAD_PARAMETER"),
        (egl::BAD_SURFACE, "BAD_SURFACE"),
        (egl::CONTEXT_LOST, "CONTEXT_LOST"),
    ] {
        assert_eq!(error_str(error), name);
    }
    assert_eq!(error_str(0x1234_5678), "UNKNOWN");
}

#[test]
fn the_debug_callback_takes_a_message_with_or_without_command_and_text() {
    let command = CString::new("eglSwapBuffers").unwrap();
    let message = CString::new("the surface is lost").unwrap();
    let no_label: EGLLabelKHR = std::ptr::null();
    let no_text: *const EGLchar = std::ptr::null();

    for message_type in [
        egl::DEBUG_MSG_CRITICAL_KHR,
        egl::DEBUG_MSG_ERROR_KHR,
        egl::DEBUG_MSG_WARN_KHR,
        egl::DEBUG_MSG_INFO_KHR,
        0,
    ] {
        egl_debug_log(
            egl::BAD_SURFACE,
            command.as_ptr().cast(),
            message_type as EGLint,
            no_label,
            no_label,
            message.as_ptr().cast(),
        );
        egl_debug_log(
            egl::BAD_SURFACE,
            no_text,
            message_type as EGLint,
            no_label,
            no_label,
            no_text,
        );
    }
}
