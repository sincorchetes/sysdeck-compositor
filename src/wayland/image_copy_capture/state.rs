// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The state and the user data of the protocol objects

use super::*;

/// Data associated with the image copy capture manager global.
#[allow(missing_debug_implementations)]
pub struct ImageCopyCaptureGlobalData {
    pub(super) filter: Box<dyn Fn(&Client) -> bool + Send + Sync>,
}

impl std::fmt::Debug for ImageCopyCaptureGlobalData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageCopyCaptureGlobalData")
            .finish_non_exhaustive()
    }
}

/// User data for session protocol resources.
#[doc(hidden)]
#[derive(Debug)]
pub struct SessionData {
    pub(super) inner: Arc<Mutex<SessionInner>>,
    pub(super) user_data: Arc<UserDataMap>,
}

/// User data for cursor session protocol resources.
#[doc(hidden)]
#[derive(Debug)]
pub struct CursorSessionData {
    pub(super) inner: Arc<Mutex<CursorSessionInner>>,
    pub(super) user_data: Arc<UserDataMap>,
}

/// User data for frame protocol resources.
#[doc(hidden)]
#[derive(Debug)]
pub struct FrameData {
    pub(super) inner: Arc<Mutex<FrameInner>>,
}

/// State of the image copy capture protocol.
#[derive(Debug)]
pub struct ImageCopyCaptureState {
    pub(super) global: GlobalId,
    pub(super) sessions: Vec<SessionRef>,
    pub(super) cursor_sessions: Vec<CursorSessionRef>,
}

impl ImageCopyCaptureState {
    /// Register a new [`ExtImageCopyCaptureManagerV1`] global.
    pub fn new<D>(display: &DisplayHandle) -> Self
    where
        D: ImageCopyCaptureHandler,
    {
        Self::new_with_filter::<D, _>(display, |_| true)
    }

    /// Register a new [`ExtImageCopyCaptureManagerV1`] global with a client filter.
    pub fn new_with_filter<D, F>(display: &DisplayHandle, filter: F) -> Self
    where
        D: ImageCopyCaptureHandler,
        F: Fn(&Client) -> bool + Clone + Send + Sync + 'static,
    {
        let global = display.create_global::<D, ExtImageCopyCaptureManagerV1, _>(
            1,
            ImageCopyCaptureGlobalData {
                filter: Box::new(filter),
            },
        );

        Self {
            global,
            sessions: Vec::new(),
            cursor_sessions: Vec::new(),
        }
    }

    /// Get the [`GlobalId`] of the image copy capture manager.
    pub fn global(&self) -> GlobalId {
        self.global.clone()
    }

    /// Get all active sessions.
    pub fn sessions(&self) -> &[SessionRef] {
        &self.sessions
    }

    /// Get all active cursor sessions.
    pub fn cursor_sessions(&self) -> &[CursorSessionRef] {
        &self.cursor_sessions
    }

    /// Clean up dead sessions.
    pub fn cleanup(&mut self) {
        self.sessions.retain(|s| s.alive());
        self.cursor_sessions.retain(|s| s.alive());
    }
}

// ============================================================================
// Dispatch implementations
// ============================================================================
