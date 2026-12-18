// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The requests of the frame

use super::*;

impl<D> Dispatch2<ExtImageCopyCaptureFrameV1, D> for FrameData
where
    D: ImageCopyCaptureHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        resource: &ExtImageCopyCaptureFrameV1,
        request: ext_image_copy_capture_frame_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_image_copy_capture_frame_v1::Request::AttachBuffer { buffer } => {
                let mut inner = self.inner.lock().unwrap();
                if inner.capture_requested {
                    // Protocol error: can't attach after capture
                    return;
                }
                inner.buffer = Some(buffer);
            }
            ext_image_copy_capture_frame_v1::Request::DamageBuffer { x, y, width, height } => {
                let mut inner = self.inner.lock().unwrap();
                if inner.capture_requested {
                    return;
                }
                // Validate coordinates
                if x < 0 || y < 0 || width <= 0 || height <= 0 {
                    return;
                }
                inner.damage.push(Rectangle {
                    loc: (x, y).into(),
                    size: (width, height).into(),
                });
            }
            ext_image_copy_capture_frame_v1::Request::Capture => {
                let frame_ref = FrameRef {
                    obj: resource.clone(),
                    inner: self.inner.clone(),
                };

                {
                    let mut inner = self.inner.lock().unwrap();
                    if inner.capture_requested {
                        return;
                    }
                    inner.capture_requested = true;

                    // A frame that failed before the capture (its session was resized or stopped) has no
                    // event to send until the client asks: the answer to a capture is `ready` or `failed`.
                    if let Some(reason) = inner.failed {
                        resource.failed(reason);
                        return;
                    }

                    let buffer = match inner.buffer.as_ref() {
                        Some(b) => b,
                        None => {
                            inner.fail(resource, FailureReason::BufferConstraints);
                            return;
                        }
                    };

                    match inner.constraints.as_ref() {
                        Some(constraints) => {
                            if let Err(reason) = validate_buffer(buffer, constraints) {
                                inner.fail(resource, reason);
                                return;
                            }
                        }
                        None => {
                            // Session was never properly initialized
                            inner.fail(resource, FailureReason::BufferConstraints);
                            return;
                        }
                    }
                }

                // Find the session this frame belongs to
                let copy_capture_state = state.image_copy_capture_state();

                // Try regular sessions first
                for session in &copy_capture_state.sessions {
                    let session_inner = session.inner.lock().unwrap();
                    if session_inner.active_frame.as_ref() == Some(&frame_ref) {
                        drop(session_inner);
                        let session_ref = session.clone();
                        let frame = Frame {
                            frame: frame_ref,
                            completed: false,
                        };
                        state.frame(&session_ref, frame);
                        return;
                    }
                }

                // Try cursor sessions
                for session in &copy_capture_state.cursor_sessions {
                    let session_inner = session.inner.lock().unwrap();
                    if session_inner.active_frame.as_ref() == Some(&frame_ref) {
                        drop(session_inner);
                        let session_ref = session.clone();
                        let frame = Frame {
                            frame: frame_ref,
                            completed: false,
                        };
                        state.cursor_frame(&session_ref, frame);
                        return;
                    }
                }

                // Frame not found in any session
                self.inner.lock().unwrap().fail(resource, FailureReason::Unknown);
            }
            ext_image_copy_capture_frame_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        resource: &ExtImageCopyCaptureFrameV1,
    ) {
        let frame_ref = FrameRef {
            obj: resource.clone(),
            inner: self.inner.clone(),
        };

        // Remove the frame from whichever session holds it
        for session in &state.image_copy_capture_state().sessions {
            session
                .inner
                .lock()
                .unwrap()
                .active_frame
                .take_if(|f| f == &frame_ref);
        }
        for session in &state.image_copy_capture_state().cursor_sessions {
            session
                .inner
                .lock()
                .unwrap()
                .active_frame
                .take_if(|f| f == &frame_ref);
        }

        state.frame_aborted(frame_ref);
    }
}
