// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The cursor capture session

use super::*;

/// Inner state for a cursor capture session.
#[derive(Debug)]
pub(super) struct CursorSessionInner {
    pub(super) session_obj: Option<ExtImageCopyCaptureSessionV1>,
    pub(super) stopped: bool,
    pub(super) constraints: Option<BufferConstraints>,
    pub(super) source: ImageCaptureSource,
    pub(super) position: Option<crate::utils::Point<i32, BufferCoords>>,
    pub(super) hotspot: crate::utils::Point<i32, BufferCoords>,
    pub(super) active_frame: Option<FrameRef>,
    pub(super) pointer: WlPointer,
}

impl CursorSessionInner {
    pub(super) fn new(source: ImageCaptureSource, pointer: WlPointer) -> Self {
        Self {
            session_obj: None,
            stopped: false,
            constraints: None,
            source,
            position: None,
            hotspot: crate::utils::Point::from((0, 0)),
            active_frame: None,
            pointer,
        }
    }
}

/// A cloneable reference to a cursor capture session.
#[derive(Debug, Clone)]
pub struct CursorSessionRef {
    pub(super) obj: ExtImageCopyCaptureCursorSessionV1,
    pub(super) inner: Arc<Mutex<CursorSessionInner>>,
    pub(super) user_data: Arc<UserDataMap>,
}

impl PartialEq for CursorSessionRef {
    fn eq(&self, other: &Self) -> bool {
        self.obj == other.obj
    }
}

impl IsAlive for CursorSessionRef {
    fn alive(&self) -> bool {
        self.obj.is_alive() && !self.inner.lock().unwrap().stopped
    }
}

/// A frame whose buffer was sized for the old constraints fails when the size changes
pub(super) fn fail_active_frame_on_resize(
    active_frame: Option<&FrameRef>,
    old: Option<&BufferConstraints>,
    new: &BufferConstraints,
) {
    let (Some(frame), Some(old)) = (active_frame, old) else {
        return;
    };
    if old.size != new.size {
        frame
            .inner
            .lock()
            .unwrap()
            .fail(&frame.obj, FailureReason::BufferConstraints);
    }
}

impl CursorSessionRef {
    /// Update the buffer constraints for cursor capture.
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

        if let Some(session_obj) = inner.session_obj.as_ref() {
            session_obj.buffer_size(constraints.size.w as u32, constraints.size.h as u32);
            for fmt in &constraints.shm {
                session_obj.shm_format(*fmt);
            }
            #[cfg(feature = "backend_drm")]
            if let Some(dma) = constraints.dma.as_ref() {
                let node = Vec::from(dma.node.dev_id().to_ne_bytes());
                session_obj.dmabuf_device(node);
                for (fmt, modifiers) in &dma.formats {
                    let modifiers = modifiers
                        .iter()
                        .flat_map(|modifier| u64::from(*modifier).to_ne_bytes())
                        .collect::<Vec<u8>>();
                    session_obj.dmabuf_format(*fmt as u32, modifiers);
                }
            }
            session_obj.done();
        }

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

    /// Get the pointer for the session.
    pub fn pointer(&self) -> WlPointer {
        self.inner.lock().unwrap().pointer.clone()
    }

    /// Whether the cursor is currently on this capture source.
    pub fn has_cursor(&self) -> bool {
        self.inner.lock().unwrap().position.is_some()
    }

    /// Update the cursor position on this capture source.
    ///
    /// Pass `None` when the cursor leaves the capture source.
    pub fn set_cursor_pos(&self, position: Option<crate::utils::Point<i32, BufferCoords>>) {
        if !self.obj.is_alive() {
            return;
        }

        let mut inner = self.inner.lock().unwrap();

        if inner.position == position {
            return;
        }

        if inner.position.is_none() && position.is_some() {
            self.obj.enter();
            self.obj.hotspot(inner.hotspot.x, inner.hotspot.y);
        }

        if let Some(new_pos) = position {
            self.obj.position(new_pos.x, new_pos.y);
        } else if inner.position.is_some() {
            self.obj.leave();
        }

        inner.position = position;
    }

    /// Update the cursor hotspot.
    pub fn set_cursor_hotspot(&self, hotspot: impl Into<crate::utils::Point<i32, BufferCoords>>) {
        if !self.obj.is_alive() {
            return;
        }

        let hotspot = hotspot.into();
        let mut inner = self.inner.lock().unwrap();

        if inner.hotspot == hotspot {
            return;
        }

        inner.hotspot = hotspot;
        if inner.position.is_some() {
            self.obj.hotspot(hotspot.x, hotspot.y);
        }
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

/// An owned cursor capture session.
#[derive(Debug)]
pub struct CursorSession(pub(super) CursorSessionRef);

impl ops::Deref for CursorSession {
    type Target = CursorSessionRef;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl PartialEq<CursorSessionRef> for CursorSession {
    fn eq(&self, other: &CursorSessionRef) -> bool {
        self.0 == *other
    }
}

impl Drop for CursorSession {
    fn drop(&mut self) {
        let mut inner = self.0.inner.lock().unwrap();

        if !self.0.obj.is_alive() || inner.stopped {
            return;
        }

        if let Some(session_obj) = inner.session_obj.as_ref() {
            session_obj.stopped();
        }
        inner.constraints.take();

        if let Some(frame) = inner.active_frame.take() {
            frame
                .inner
                .lock()
                .unwrap()
                .fail(&frame.obj, FailureReason::Stopped);
        }

        inner.stopped = true;
    }
}

impl CursorSession {
    /// Explicitly stop this session.
    pub fn stop(self) {
        drop(self);
    }

    /// Get a cloneable reference to this session.
    pub fn as_ref(&self) -> CursorSessionRef {
        self.0.clone()
    }
}

// ============================================================================
// Frame types
// ============================================================================
