// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The capture frame

use super::*;

/// How many damage rectangles a frame keeps before its capture. Past it they become one that
/// covers the whole buffer: the client loses nothing, only the detail of what changed.
pub(super) const MAX_FRAME_DAMAGE: usize = 1024;

/// The side of the rectangle that stands for all of a buffer whose size is not known.
const WHOLE_BUFFER: i32 = 1 << 20;

/// Inner state for a capture frame.
#[derive(Debug)]
pub(super) struct FrameInner {
    /// Buffer constraints for validation.
    pub(super) constraints: Option<BufferConstraints>,
    pub(super) buffer: Option<WlBuffer>,
    pub(super) damage: Vec<Rectangle<i32, BufferCoords>>,
    /// Reference to parent session (stored for future use).
    #[allow(dead_code)]
    pub(super) session_obj: Weak<ExtImageCopyCaptureSessionV1>,
    pub(super) capture_requested: bool,
    pub(super) failed: Option<FailureReason>,
    pub(super) ready: bool,
}

impl FrameInner {
    pub(super) fn new(
        session_obj: ExtImageCopyCaptureSessionV1,
        constraints: Option<BufferConstraints>,
    ) -> Self {
        Self {
            constraints,
            buffer: None,
            damage: Vec::new(),
            session_obj: session_obj.downgrade(),
            capture_requested: false,
            failed: None,
            ready: false,
        }
    }

    /// Keeps a rectangle the client marked as damaged, under [`MAX_FRAME_DAMAGE`]. Past the cap the
    /// list becomes the whole buffer, which already covers whatever comes after it.
    pub(super) fn add_damage(&mut self, damage: Rectangle<i32, BufferCoords>) {
        let whole = self.whole_buffer();
        if self.damage.first() == Some(&whole) {
            return;
        }
        if self.damage.len() < MAX_FRAME_DAMAGE {
            self.damage.push(damage);
            return;
        }
        self.damage.clear();
        self.damage.push(whole);
    }

    /// The rectangle of the whole buffer: the size the session asks for, or one larger than any
    /// buffer when the frame has no constraints (its capture fails then, whatever the damage).
    fn whole_buffer(&self) -> Rectangle<i32, BufferCoords> {
        let size = self
            .constraints
            .as_ref()
            .map_or((WHOLE_BUFFER, WHOLE_BUFFER).into(), |constraints| {
                constraints.size
            });
        Rectangle::from_size(size)
    }

    pub(super) fn fail(&mut self, frame: &ExtImageCopyCaptureFrameV1, reason: FailureReason) {
        if self.ready || self.failed.is_some() {
            return;
        }
        self.failed = Some(reason);
        if self.capture_requested {
            frame.failed(reason);
        }
    }
}

/// A cloneable reference to a capture frame.
///
/// Used for tracking the active frame within a session.
#[derive(Clone, Debug)]
pub struct FrameRef {
    pub(super) obj: ExtImageCopyCaptureFrameV1,
    pub(super) inner: Arc<Mutex<FrameInner>>,
}

impl PartialEq for FrameRef {
    fn eq(&self, other: &Self) -> bool {
        self.obj == other.obj
    }
}

impl FrameRef {
    /// Get the buffer attached to this frame.
    ///
    /// # Panics
    ///
    /// Panics if no buffer has been attached (should only be called after
    /// the capture request has been received).
    pub fn buffer(&self) -> WlBuffer {
        self.inner
            .lock()
            .unwrap()
            .buffer
            .clone()
            .expect("no buffer attached")
    }

    /// Get the damage regions for this frame.
    pub fn damage(&self) -> Vec<Rectangle<i32, BufferCoords>> {
        self.inner.lock().unwrap().damage.clone()
    }

    /// Check if this frame has already failed.
    pub fn has_failed(&self) -> bool {
        self.inner.lock().unwrap().failed.is_some()
    }
}

/// An owned capture frame.
///
/// The compositor receives frames via [`ImageCopyCaptureHandler::frame`] and
/// must call either [`Frame::success`] or [`Frame::fail`] to complete the capture.
///
/// If the frame is dropped without calling either method, it will automatically fail.
#[derive(Debug)]
pub struct Frame {
    pub(super) frame: FrameRef,
    pub(super) completed: bool,
}

impl ops::Deref for Frame {
    type Target = FrameRef;
    fn deref(&self) -> &FrameRef {
        &self.frame
    }
}

impl PartialEq<FrameRef> for Frame {
    fn eq(&self, other: &FrameRef) -> bool {
        self.frame == *other
    }
}

impl Frame {
    /// Signal successful capture.
    ///
    /// # Arguments
    ///
    /// * `transform` - The transform applied to the captured content
    /// * `damage` - Optional damage regions, or `None` for full damage
    /// * `presented` - The presentation timestamp
    pub fn success(
        mut self,
        transform: impl Into<Transform>,
        damage: impl Into<Option<Vec<Rectangle<i32, BufferCoords>>>>,
        presented: impl Into<Duration>,
    ) {
        {
            let inner = self.frame.inner.lock().unwrap();
            if !inner.capture_requested || inner.failed.is_some() {
                return;
            }
        }

        self.frame.obj.transform(transform.into().into());
        for damage in damage.into().into_iter().flatten() {
            self.frame
                .obj
                .damage(damage.loc.x, damage.loc.y, damage.size.w, damage.size.h);
        }

        let time = presented.into();
        let tv_sec_hi = (time.as_secs() >> 32) as u32;
        let tv_sec_lo = (time.as_secs() & 0xFFFFFFFF) as u32;
        let tv_nsec = time.subsec_nanos();
        self.frame.obj.presentation_time(tv_sec_hi, tv_sec_lo, tv_nsec);

        self.frame.inner.lock().unwrap().ready = true;
        self.frame.obj.ready();

        // Prevent drop from sending fail
        self.completed = true;
    }

    /// Signal failed capture.
    pub fn fail(mut self, reason: FailureReason) {
        self.frame.inner.lock().unwrap().fail(&self.frame.obj, reason);
        // Prevent drop from sending fail again
        self.completed = true;
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        if !self.completed {
            // If success() or fail() wasn't called, send Unknown failure
            self.frame
                .inner
                .lock()
                .unwrap()
                .fail(&self.frame.obj, FailureReason::Unknown);
        }
    }
}

// ============================================================================
// Handler trait
// ============================================================================
