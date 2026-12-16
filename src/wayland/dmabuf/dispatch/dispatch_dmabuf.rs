// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Dispatch of the `zwp_linux_dmabuf_v1` resource.

use super::*;

impl<D> Dispatch2<zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1, D> for DmabufData
where
    D: Dispatch<zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, DmabufParamsData>
        + Dispatch<zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1, DmabufFeedbackData>
        + DmabufHandler
        + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &Client,
        _resource: &zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
        request: zwp_linux_dmabuf_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zwp_linux_dmabuf_v1::Request::Destroy => {}

            zwp_linux_dmabuf_v1::Request::CreateParams { params_id } => {
                data_init.init(
                    params_id,
                    DmabufParamsData {
                        id: self.id,
                        used: AtomicBool::new(false),
                        formats: self.formats.clone(),
                        modifier: Mutex::new(None),
                        planes: Mutex::new(Vec::with_capacity(MAX_PLANES)),
                        node: Mutex::new(None),
                    },
                );
            }

            zwp_linux_dmabuf_v1::Request::GetDefaultFeedback { id } => {
                let feedback = data_init.init(
                    id,
                    DmabufFeedbackData {
                        known_default_feedbacks: self.known_default_feedbacks.clone(),
                        surface: None,
                    },
                );

                self.known_default_feedbacks
                    .lock()
                    .unwrap()
                    .push(feedback.downgrade());

                self.default_feedback
                    .as_ref()
                    .unwrap()
                    .lock()
                    .unwrap()
                    .send(&feedback);
            }

            zwp_linux_dmabuf_v1::Request::GetSurfaceFeedback { id, surface } => {
                let feedback = data_init.init(
                    id,
                    DmabufFeedbackData {
                        known_default_feedbacks: self.known_default_feedbacks.clone(),
                        surface: Some(surface.downgrade()),
                    },
                );

                if compositor::with_states(&surface, |states| {
                    states.data_map.get::<SurfaceDmabufFeedbackState>().is_none()
                }) {
                    let new_feedback = state
                        .new_surface_feedback(&surface, &DmabufGlobal { id: self.id })
                        .unwrap_or_else(|| self.default_feedback.as_ref().unwrap().lock().unwrap().clone());
                    compositor::with_states(&surface, |states| {
                        states
                            .data_map
                            .insert_if_missing_threadsafe(|| SurfaceDmabufFeedbackState {
                                inner: Arc::new(Mutex::new(SurfaceDmabufFeedbackStateInner {
                                    feedback: new_feedback,
                                    known_instances: Vec::new(),
                                })),
                            });
                    });
                }

                let surface_feedback = compositor::with_states(&surface, |states| {
                    let feedback_state = states.data_map.get::<SurfaceDmabufFeedbackState>().unwrap();
                    feedback_state.add_instance(&feedback)
                });

                surface_feedback.send(&feedback);
            }

            _ => unreachable!(),
        }
    }
}
