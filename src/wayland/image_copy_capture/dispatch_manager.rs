// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The manager global and its requests

use super::*;

impl<D> GlobalDispatch2<ExtImageCopyCaptureManagerV1, D> for ImageCopyCaptureGlobalData
where
    D: ImageCopyCaptureHandler,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<ExtImageCopyCaptureManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }

    fn can_view(&self, client: &Client) -> bool {
        (self.filter)(client)
    }
}

impl<D> Dispatch2<ExtImageCopyCaptureManagerV1, D> for GlobalData
where
    D: ImageCopyCaptureHandler,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        _resource: &ExtImageCopyCaptureManagerV1,
        request: ext_image_copy_capture_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            ext_image_copy_capture_manager_v1::Request::CreateSession {
                session,
                source,
                options,
            } => {
                let Some(capture_source) = ImageCaptureSource::from_resource(&source) else {
                    // Invalid source - create stopped session
                    let inner = Arc::new(Mutex::new(SessionInner {
                        stopped: true,
                        constraints: None,
                        draw_cursors: false,
                        source: ImageCaptureSource::new(),
                        active_frame: None,
                    }));
                    let user_data = Arc::new(UserDataMap::new());
                    let obj = data_init.init(
                        session,
                        SessionData {
                            inner: inner.clone(),
                            user_data: user_data.clone(),
                        },
                    );
                    obj.stopped();
                    return;
                };

                let draw_cursors = options
                    .into_result()
                    .map(|o| o.contains(ext_image_copy_capture_manager_v1::Options::PaintCursors))
                    .unwrap_or(false);
                let inner = Arc::new(Mutex::new(SessionInner::new(
                    capture_source.clone(),
                    draw_cursors,
                )));
                let user_data = Arc::new(UserDataMap::new());

                let obj = data_init.init(
                    session,
                    SessionData {
                        inner: inner.clone(),
                        user_data: user_data.clone(),
                    },
                );

                let session_ref = SessionRef {
                    obj,
                    inner,
                    user_data,
                };

                if let Some(constraints) = state.capture_constraints(&capture_source) {
                    session_ref.update_constraints(constraints);
                    state
                        .image_copy_capture_state()
                        .sessions
                        .push(session_ref.clone());
                    state.new_session(Session(session_ref));
                } else {
                    // Source rejected
                    session_ref.obj.stopped();
                    session_ref.inner.lock().unwrap().stopped = true;
                }
            }
            ext_image_copy_capture_manager_v1::Request::CreatePointerCursorSession {
                session,
                source,
                pointer,
            } => {
                let Some(capture_source) = ImageCaptureSource::from_resource(&source) else {
                    // Invalid source - create stopped session
                    let inner = Arc::new(Mutex::new(CursorSessionInner::new(
                        ImageCaptureSource::new(),
                        pointer,
                    )));
                    inner.lock().unwrap().stopped = true;
                    let user_data = Arc::new(UserDataMap::new());
                    let obj = data_init.init(session, CursorSessionData { inner, user_data });
                    // Note: cursor session doesn't have a stopped event
                    let _ = obj;
                    return;
                };

                let inner = Arc::new(Mutex::new(CursorSessionInner::new(
                    capture_source.clone(),
                    pointer.clone(),
                )));
                let user_data = Arc::new(UserDataMap::new());

                let obj = data_init.init(
                    session,
                    CursorSessionData {
                        inner: inner.clone(),
                        user_data: user_data.clone(),
                    },
                );

                let session_ref = CursorSessionRef {
                    obj,
                    inner,
                    user_data,
                };

                if let Some(constraints) = state.cursor_capture_constraints(&capture_source, &pointer) {
                    session_ref.update_constraints(constraints);
                    state
                        .image_copy_capture_state()
                        .cursor_sessions
                        .push(session_ref.clone());
                    state.new_cursor_session(CursorSession(session_ref));
                } else {
                    session_ref.inner.lock().unwrap().stopped = true;
                }
            }
            ext_image_copy_capture_manager_v1::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}
