// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The requests of the session and the cursor session

use super::*;

impl<D> Dispatch2<ExtImageCopyCaptureSessionV1, D> for SessionData
where
    D: ImageCopyCaptureHandler,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        resource: &ExtImageCopyCaptureSessionV1,
        request: ext_image_copy_capture_session_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_image_copy_capture_session_v1::Request::CreateFrame { frame } => {
                if self.inner.lock().unwrap().active_frame.is_some() {
                    resource.post_error(
                        ext_image_copy_capture_session_v1::Error::DuplicateFrame,
                        "create_frame sent before the previous frame was destroyed",
                    );
                    return;
                }
                let constraints = self.inner.lock().unwrap().constraints.clone();
                let inner = Arc::new(Mutex::new(FrameInner::new(resource.clone(), constraints)));
                let obj = data_init.init(frame, FrameData { inner: inner.clone() });
                self.inner.lock().unwrap().active_frame = Some(FrameRef { obj, inner });
            }
            ext_image_copy_capture_session_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        resource: &ExtImageCopyCaptureSessionV1,
    ) {
        let session_ref = SessionRef {
            obj: resource.clone(),
            inner: self.inner.clone(),
            user_data: self.user_data.clone(),
        };
        state.session_destroyed(session_ref);
        // Without this the list only grows, and every frame request walks all of it.
        state
            .image_copy_capture_state()
            .sessions
            .retain(|session| session.obj != *resource);
    }
}

// Dispatch for session created from cursor session's get_capture_session
impl<D> Dispatch2<ExtImageCopyCaptureSessionV1, D> for CursorSessionData
where
    D: ImageCopyCaptureHandler,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        resource: &ExtImageCopyCaptureSessionV1,
        request: ext_image_copy_capture_session_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_image_copy_capture_session_v1::Request::CreateFrame { frame } => {
                if self.inner.lock().unwrap().active_frame.is_some() {
                    resource.post_error(
                        ext_image_copy_capture_session_v1::Error::DuplicateFrame,
                        "create_frame sent before the previous frame was destroyed",
                    );
                    return;
                }
                let constraints = self.inner.lock().unwrap().constraints.clone();
                let inner = Arc::new(Mutex::new(FrameInner::new(resource.clone(), constraints)));
                let obj = data_init.init(frame, FrameData { inner: inner.clone() });
                self.inner.lock().unwrap().active_frame = Some(FrameRef { obj, inner });
            }
            ext_image_copy_capture_session_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}

impl<D> Dispatch2<ExtImageCopyCaptureCursorSessionV1, D> for CursorSessionData
where
    D: ImageCopyCaptureHandler,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        resource: &ExtImageCopyCaptureCursorSessionV1,
        request: ext_image_copy_capture_cursor_session_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_image_copy_capture_cursor_session_v1::Request::GetCaptureSession { session } => {
                let mut inner = self.inner.lock().unwrap();

                if inner.session_obj.is_some() {
                    // The new_id must still be initialized or wayland-backend panics.
                    data_init.init(
                        session,
                        CursorSessionData {
                            inner: self.inner.clone(),
                            user_data: self.user_data.clone(),
                        },
                    );
                    resource.post_error(
                        ext_image_copy_capture_cursor_session_v1::Error::DuplicateSession,
                        "get_capture_session was already sent",
                    );
                    return;
                }

                let obj = data_init.init(
                    session,
                    CursorSessionData {
                        inner: self.inner.clone(),
                        user_data: self.user_data.clone(),
                    },
                );

                if inner.stopped {
                    obj.stopped();
                } else if let Some(constraints) = inner.constraints.as_ref() {
                    obj.buffer_size(constraints.size.w as u32, constraints.size.h as u32);
                    for fmt in &constraints.shm {
                        obj.shm_format(*fmt);
                    }
                    #[cfg(feature = "backend_drm")]
                    if let Some(dma) = constraints.dma.as_ref() {
                        let node = Vec::from(dma.node.dev_id().to_ne_bytes());
                        obj.dmabuf_device(node);
                        for (fmt, modifiers) in &dma.formats {
                            let modifiers = modifiers
                                .iter()
                                .flat_map(|modifier| u64::from(*modifier).to_ne_bytes())
                                .collect::<Vec<u8>>();
                            obj.dmabuf_format(*fmt as u32, modifiers);
                        }
                    }
                    obj.done();
                }

                inner.session_obj = Some(obj);
            }
            ext_image_copy_capture_cursor_session_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        resource: &ExtImageCopyCaptureCursorSessionV1,
    ) {
        let session_ref = CursorSessionRef {
            obj: resource.clone(),
            inner: self.inner.clone(),
            user_data: self.user_data.clone(),
        };
        state.cursor_session_destroyed(session_ref);
        state
            .image_copy_capture_state()
            .cursor_sessions
            .retain(|session| session.obj != *resource);
    }
}
