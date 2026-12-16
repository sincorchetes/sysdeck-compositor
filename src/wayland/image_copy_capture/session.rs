// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The capture session

use super::*;

/// Inner state for a capture session.
#[derive(Debug)]
pub(super) struct SessionInner {
    pub(super) stopped: bool,
    pub(super) constraints: Option<BufferConstraints>,
    pub(super) draw_cursors: bool,
    pub(super) source: ImageCaptureSource,
    pub(super) active_frame: Option<FrameRef>,
}

impl SessionInner {
    pub(super) fn new(source: ImageCaptureSource, draw_cursors: bool) -> Self {
        Self {
            stopped: false,
            constraints: None,
            draw_cursors,
            source,
            active_frame: None,
        }
    }
}

/// A cloneable reference to a capture session.
///
/// Use this to check session state or access the capture source.
/// For methods that might stop the session, use the owned [`Session`].
#[derive(Debug, Clone)]
pub struct SessionRef {
    pub(super) obj: ExtImageCopyCaptureSessionV1,
    pub(super) inner: Arc<Mutex<SessionInner>>,
    pub(super) user_data: Arc<UserDataMap>,
}

impl PartialEq for SessionRef {
    fn eq(&self, other: &Self) -> bool {
        self.obj == other.obj
    }
}

impl IsAlive for SessionRef {
    fn alive(&self) -> bool {
        self.obj.is_alive() && !self.inner.lock().unwrap().stopped
    }
}

impl SessionRef {
    /// Update the buffer constraints for this session.
    ///
    /// This sends the constraint events to the client and stores them
    /// for frame validation.
    pub fn update_constraints(&self, constraints: BufferConstraints) {
        let mut inner = self.inner.lock().unwrap();

        if !self.obj.is_alive() || inner.stopped {
            return;
        }

        fail_active_frame_on_resize(
            inner.active_frame.as_ref(),
            inner.constraints.as_ref(),
            &constraints,
        );

        self.obj
            .buffer_size(constraints.size.w as u32, constraints.size.h as u32);

        for fmt in &constraints.shm {
            self.obj.shm_format(*fmt);
        }

        #[cfg(feature = "backend_drm")]
        if let Some(dma) = constraints.dma.as_ref() {
            let node = Vec::from(dma.node.dev_id().to_ne_bytes());
            self.obj.dmabuf_device(node);
            for (fmt, modifiers) in &dma.formats {
                let modifiers = modifiers
                    .iter()
                    .flat_map(|modifier| u64::from(*modifier).to_ne_bytes())
                    .collect::<Vec<u8>>();
                self.obj.dmabuf_format(*fmt as u32, modifiers);
            }
        }

        self.obj.done();
        inner.constraints = Some(constraints);
    }

    /// Get the current buffer constraints, if set.
    pub fn current_constraints(&self) -> Option<BufferConstraints> {
        self.inner.lock().unwrap().constraints.clone()
    }

    /// Get the capture source for this session.
    pub fn source(&self) -> ImageCaptureSource {
        self.inner.lock().unwrap().source.clone()
    }

    /// Whether the compositor should draw cursors in the captured content.
    pub fn draw_cursor(&self) -> bool {
        self.inner.lock().unwrap().draw_cursors
    }

    /// Access the [`UserDataMap`] for storing compositor-specific session data.
    pub fn user_data(&self) -> &UserDataMap {
        &self.user_data
    }

    /// The client that created this session.
    ///
    /// Returns `None` once the client has disconnected.
    pub fn client(&self) -> Option<Client> {
        self.obj.client()
    }
}

/// An owned capture session.
///
/// When dropped, this session will be stopped and all pending frames will be failed.
/// The compositor receives sessions via [`ImageCopyCaptureHandler::new_session`] and
/// should store them for the duration of the capture.
#[derive(Debug)]
pub struct Session(pub(super) SessionRef);

impl ops::Deref for Session {
    type Target = SessionRef;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl PartialEq<SessionRef> for Session {
    fn eq(&self, other: &SessionRef) -> bool {
        self.0 == *other
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let mut inner = self.0.inner.lock().unwrap();

        if !self.0.obj.is_alive() || inner.stopped {
            return;
        }

        // Fail the active frame
        if let Some(frame) = inner.active_frame.take() {
            frame
                .inner
                .lock()
                .unwrap()
                .fail(&frame.obj, FailureReason::Stopped);
        }

        self.0.obj.stopped();
        inner.constraints.take();
        inner.stopped = true;
    }
}

impl Session {
    /// Explicitly stop this session.
    ///
    /// This is equivalent to dropping the session.
    pub fn stop(self) {
        drop(self);
    }

    /// Get a cloneable reference to this session.
    pub fn as_ref(&self) -> SessionRef {
        self.0.clone()
    }
}

// ============================================================================
// Cursor session types
// ============================================================================
