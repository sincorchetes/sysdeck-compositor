// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The requests of the buffer params

use super::*;

impl DmabufParamsData {
    /// Emits a protocol error if the params have already been used to create a dmabuf.
    ///
    /// This returns true if the protocol object has not been used.
    pub(super) fn ensure_unused(&self, params: &ZwpLinuxBufferParamsV1) -> bool {
        if !self.used.load(Ordering::Relaxed) {
            return true;
        }

        params.post_error(
            zwp_linux_buffer_params_v1::Error::AlreadyUsed,
            "This buffer_params has already been used to create a buffer.",
        );

        false
    }

    /// Attempt to create a Dmabuf from the parameters.
    ///
    /// This function will perform the necessary validation of all the parameters, emitting protocol errors as
    /// needed.
    ///
    /// A return value of [`None`] indicates buffer import has failed and the client has been killed.
    pub(super) fn create_dmabuf(
        &self,
        params: &ZwpLinuxBufferParamsV1,
        width: i32,
        height: i32,
        format: u32,
        flags: WEnum<zwp_linux_buffer_params_v1::Flags>,
        _node: Option<libc::dev_t>,
    ) -> Option<Dmabuf> {
        // We cannot create a dmabuf if the parameters have already been used.
        if !self.ensure_unused(params) {
            return None;
        }

        self.used.store(true, Ordering::Relaxed);

        let format = match Fourcc::try_from(format) {
            Ok(format) => format,
            Err(_) => {
                params.post_error(
                    zwp_linux_buffer_params_v1::Error::InvalidFormat,
                    format!("Format {format:x} is not supported"),
                );

                return None;
            }
        };

        // Validate buffer parameters:
        // 1. Must have known format
        if !self.formats.contains_key(&format) {
            params.post_error(
                zwp_linux_buffer_params_v1::Error::InvalidFormat,
                // not `{format:?}`: the crate cannot print every value it lists as a fourcc (the big-endian
                // flag alone is one) and panics, and the value comes from the client
                format!("Format {:x} is not supported.", format as u32),
            );
            return None;
        }

        // 2. and 3. The size and every plane have to be what a buffer can be
        let mut planes = self.planes.lock().unwrap();
        let bounds = planes
            .iter()
            .map(|plane| PlaneBounds {
                index: plane.plane_idx,
                offset: plane.offset,
                stride: plane.stride,
                file_size: file_size(&plane.fd),
            })
            .collect::<Vec<_>>();
        if let Err((error, message)) = check_bounds(width, height, &bounds) {
            // the client is gone after this; nothing of the buffer is built
            params.post_error(error, message);
            return None;
        }

        let modifier = self.modifier.lock().unwrap().unwrap_or(Modifier::Invalid);
        let mut buf = Dmabuf::builder(
            (width, height),
            format,
            modifier,
            dmabuf_flags_from_wire(flags.into()),
        );

        planes.sort_by_key(|plane| plane.plane_idx);
        for (i, plane) in planes.drain(..).enumerate() {
            if plane.plane_idx != i as u32 {
                // After sorting, plane indices should be consecutive and start at 0.
                params.post_error(
                    zwp_linux_buffer_params_v1::Error::Incomplete,
                    "missing or too many planes to create a buffer",
                );
                return None;
            }
            buf.add_plane(plane.fd, plane.offset, plane.stride);
        }

        #[cfg(feature = "backend_drm")]
        if let Some(node) = _node.and_then(|node| DrmNode::from_dev_id(node).ok()) {
            buf.set_node(node);
        }

        let dmabuf = match buf.build() {
            Some(buf) => buf,

            None => {
                params.post_error(
                    zwp_linux_buffer_params_v1::Error::Incomplete,
                    "Provided buffer is incomplete, it has zero planes",
                );
                return None;
            }
        };

        Some(dmabuf)
    }
}
