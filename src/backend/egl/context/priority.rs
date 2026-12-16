// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The priority of an EGL context

use super::*;

/// Defines the priority for an [`EGLContext`]
///
/// The priority a context was actually created with can be
/// queried with `EGLContext::get_context_priority`. This may
/// higher or lower than what was requested depending on extension
/// support and driver details.
///
/// See: <https://registry.khronos.org/EGL/extensions/IMG/EGL_IMG_context_priority.txt>
/// See: <https://registry.khronos.org/EGL/extensions/NV/EGL_NV_context_priority_realtime.txt>
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContextPriority {
    /// RealTime priority
    ///
    /// Note: This might require special system privileges like `CAP_SYS_NICE`
    /// or having DRM master to succeed.
    RealTime,
    /// High priority
    ///
    /// Note: This might require special system privileges like `CAP_SYS_NICE`
    /// or having DRM master to succeed.
    High,
    /// Medium priority
    ///
    /// Default if not specified
    #[default]
    Medium,
    /// Low priority
    Low,
}

impl TryFrom<ffi::egl::types::EGLenum> for ContextPriority {
    type Error = EGLError;

    #[inline]
    fn try_from(value: ffi::egl::types::EGLenum) -> Result<Self, Self::Error> {
        let priority = match value {
            ffi::egl::CONTEXT_PRIORITY_REALTIME_NV => ContextPriority::RealTime,
            ffi::egl::CONTEXT_PRIORITY_HIGH_IMG => ContextPriority::High,
            ffi::egl::CONTEXT_PRIORITY_MEDIUM_IMG => ContextPriority::Medium,
            ffi::egl::CONTEXT_PRIORITY_LOW_IMG => ContextPriority::Low,
            _ => return Err(EGLError::BadParameter),
        };
        Ok(priority)
    }
}

impl From<ContextPriority> for ffi::egl::types::EGLenum {
    #[inline]
    fn from(value: ContextPriority) -> Self {
        match value {
            ContextPriority::RealTime => ffi::egl::CONTEXT_PRIORITY_REALTIME_NV,
            ContextPriority::High => ffi::egl::CONTEXT_PRIORITY_HIGH_IMG,
            ContextPriority::Medium => ffi::egl::CONTEXT_PRIORITY_MEDIUM_IMG,
            ContextPriority::Low => ffi::egl::CONTEXT_PRIORITY_LOW_IMG,
        }
    }
}
