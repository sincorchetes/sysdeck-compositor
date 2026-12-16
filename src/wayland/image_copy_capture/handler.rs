// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The handler trait of the image copy capture protocol

use super::*;

/// Handler trait for the image copy capture protocol.
///
/// Implement this on your compositor's state type to handle capture requests.
pub trait ImageCopyCaptureHandler:
    GlobalDispatch<ExtImageCopyCaptureManagerV1, ImageCopyCaptureGlobalData>
    + Dispatch<ExtImageCopyCaptureManagerV1, GlobalData>
    + Dispatch<ExtImageCopyCaptureSessionV1, SessionData>
    + Dispatch<ExtImageCopyCaptureSessionV1, CursorSessionData>
    + Dispatch<ExtImageCopyCaptureCursorSessionV1, CursorSessionData>
    + Dispatch<ExtImageCopyCaptureFrameV1, FrameData>
    + 'static
{
    /// Returns a mutable reference to the [`ImageCopyCaptureState`] delegate type.
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState;

    /// Return buffer constraints for capturing the given source.
    ///
    /// Return `None` to reject capture of this source (e.g., if permissions
    /// are not granted or the source is invalid).
    fn capture_constraints(&mut self, source: &ImageCaptureSource) -> Option<BufferConstraints>;

    /// Return buffer constraints for capturing the cursor on the given source.
    ///
    /// Return `None` if cursor capture is not supported for this source.
    fn cursor_capture_constraints(
        &mut self,
        source: &ImageCaptureSource,
        pointer: &WlPointer,
    ) -> Option<BufferConstraints> {
        let _ = source;
        let _ = pointer;
        None
    }

    /// Called when a new capture session is created.
    ///
    /// The compositor should store this session and call
    /// [`SessionRef::update_constraints`] when the capture constraints change.
    fn new_session(&mut self, session: Session);

    /// Called when a new cursor capture session is created.
    fn new_cursor_session(&mut self, session: CursorSession) {
        let _ = session;
    }

    /// Called when a frame capture is requested.
    ///
    /// The compositor should render the captured content to the frame's buffer
    /// and call either [`Frame::success`] or [`Frame::fail`].
    fn frame(&mut self, session: &SessionRef, frame: Frame);

    /// Called when a cursor frame capture is requested.
    fn cursor_frame(&mut self, session: &CursorSessionRef, frame: Frame) {
        let _ = session;
        frame.fail(FailureReason::Unknown);
    }

    /// Called when a frame is aborted (e.g., buffer destroyed before capture)
    /// or the client disconnects.
    ///
    /// Note: In case of implicit destruction the order is undefined and might
    /// not follow explicit protocol definitions.
    fn frame_aborted(&mut self, frame: FrameRef) {
        let _ = frame;
    }

    /// Called when a session is destroyed.
    ///
    /// Note: Destruction might happen explicitly by the client, or implicitly
    /// when the client quits. In case of implicit destruction the order the
    /// callbacks are called in is undefined.
    fn session_destroyed(&mut self, session: SessionRef) {
        let _ = session;
    }

    /// Called when a cursor session is destroyed.
    ///
    /// Note: Destruction might happen explicitly by the client, or implicitly
    /// when the client quits. In case of implicit destruction the order the
    /// callbacks are called in is undefined.
    fn cursor_session_destroyed(&mut self, session: CursorSessionRef) {
        let _ = session;
    }
}

// ============================================================================
// State and data types
// ============================================================================
