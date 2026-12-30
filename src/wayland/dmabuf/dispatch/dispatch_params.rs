// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Dispatch of the `zwp_linux_buffer_params_v1` resource.

use super::*;

impl<D> Dispatch2<zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, D> for DmabufParamsData
where
    D: Dispatch<wl_buffer::WlBuffer, Dmabuf> + BufferHandler + DmabufHandler,
{
    fn request(
        &self,
        state: &mut D,
        client: &Client,
        params: &zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
        request: zwp_linux_buffer_params_v1::Request,
        dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zwp_linux_buffer_params_v1::Request::Destroy => {}

            zwp_linux_buffer_params_v1::Request::Add {
                fd,
                plane_idx,
                offset,
                stride,
                modifier_hi,
                modifier_lo,
            } => {
                if !self.ensure_unused(params) {
                    return;
                }

                // Plane index should not be too large
                if plane_idx as usize >= MAX_PLANES {
                    params.post_error(
                        zwp_linux_buffer_params_v1::Error::PlaneIdx,
                        format!("Plane index {plane_idx} is out of bounds"),
                    );
                    return;
                }

                let mut planes = self.planes.lock().unwrap();

                // Is the index already set?
                if planes.iter().any(|plane| plane.plane_idx == plane_idx) {
                    params.post_error(
                        zwp_linux_buffer_params_v1::Error::PlaneSet,
                        format!("Plane index {plane_idx} is already set."),
                    );
                    return;
                }

                if !state.dmabuf_state().held_plane_fds.try_hold(client.id()) {
                    refuse_more_fds(params);
                    return;
                }

                planes.push(Plane {
                    fd: Arc::new(fd),
                    plane_idx,
                    offset,
                    stride,
                });

                let modifier = Modifier::from(((modifier_hi as u64) << 32) + (modifier_lo as u64));
                let mut data_modifier = self.modifier.lock().unwrap();
                if let Some(data_modifier) = *data_modifier {
                    if params.version() >= 5 && modifier != data_modifier {
                        params.post_error(
                            zwp_linux_buffer_params_v1::Error::InvalidFormat,
                            format!("Planes have non-matching modifiers: {modifier:?} != {data_modifier:?}",),
                        );
                    }
                } else {
                    *data_modifier = Some(modifier);
                }
            }

            zwp_linux_buffer_params_v1::Request::SetSamplingDevice { device } => {
                if let Ok(array) = device.try_into() {
                    *self.node.lock().unwrap() = Some(dev_t::from_ne_bytes(array));
                } else {
                    params.post_error(
                        zwp_linux_buffer_params_v1::Error::InvalidDevTSize,
                        "Could not parse the dev_t provided via SetSamplingDevice",
                    );
                }
            }

            zwp_linux_buffer_params_v1::Request::Create {
                width,
                height,
                format,
                flags,
            } => {
                // create_dmabuf performs an implicit ensure_unused function call.
                if let Some(dmabuf) = self.take_dmabuf(state, client, params, width, height, format, flags) {
                    if state.dmabuf_state().globals.contains_key(&self.id) {
                        let notifier = ImportNotifier::new(
                            params.clone(),
                            dh.clone(),
                            dmabuf.clone(),
                            Import::Falliable,
                        );
                        state.dmabuf_imported(&DmabufGlobal { id: self.id }, dmabuf, notifier);
                    } else {
                        // If the dmabuf global was destroyed, we cannot import any buffers.
                        params.failed();
                    }
                }
            }

            zwp_linux_buffer_params_v1::Request::CreateImmed {
                buffer_id,
                width,
                height,
                format,
                flags,
            } => {
                // Client is killed if the if statement is not taken.
                // create_dmabuf performs an implicit ensure_unused function call.
                if let Some(dmabuf) = self.take_dmabuf(state, client, params, width, height, format, flags) {
                    if state.dmabuf_state().globals.contains_key(&self.id) {
                        // The buffer isn't technically valid during data_init, but the client is not allowed to use the buffer until ready.
                        let buffer = data_init.init(buffer_id, dmabuf.clone());
                        let notifier = ImportNotifier::new(
                            params.clone(),
                            dh.clone(),
                            dmabuf.clone(),
                            Import::Infallible(buffer),
                        );
                        state.dmabuf_imported(&DmabufGlobal { id: self.id }, dmabuf, notifier);
                    } else {
                        // Buffer import failed. The protocol documentation heavily implies killing the
                        // client is the right thing to do here.
                        params.post_error(
                            zwp_linux_buffer_params_v1::Error::InvalidWlBuffer,
                            "dmabuf global was destroyed on server",
                        );
                    }
                }
            }

            _ => unreachable!(),
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        client: ClientId,
        _params: &zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
    ) {
        let still_held = self.planes.lock().unwrap().len();
        state.dmabuf_state().held_plane_fds.release(&client, still_held);
    }
}

impl DmabufParamsData {
    /// Builds the dmabuf, and forgets in the count of the client the planes it took out of the params
    #[allow(clippy::too_many_arguments)]
    fn take_dmabuf<D: DmabufHandler>(
        &self,
        state: &mut D,
        client: &Client,
        params: &zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
        width: i32,
        height: i32,
        format: u32,
        flags: WEnum<zwp_linux_buffer_params_v1::Flags>,
    ) -> Option<Dmabuf> {
        let held = self.planes.lock().unwrap().len();
        let dmabuf = self.create_dmabuf(params, width, height, format, flags, *self.node.lock().unwrap());
        let taken = held - self.planes.lock().unwrap().len();
        state.dmabuf_state().held_plane_fds.release(&client.id(), taken);
        dmabuf
    }
}

/// Disconnects a client that keeps too many descriptors in its params. The protocol has no error
/// for it; `plane_idx` is the nearest, a plane that has no room, and the message says the rest.
fn refuse_more_fds(params: &zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1) {
    params.post_error(
        zwp_linux_buffer_params_v1::Error::PlaneIdx,
        format!("more than {MAX_HELD_PLANE_FDS} dmabuf planes of this client are in params not used yet"),
    );
}
