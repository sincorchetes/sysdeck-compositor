// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The cached state and the user data of a surface

use super::pending_cap::{merge_damage, merge_frame_callbacks};
use super::*;

/*
 * wl_surface
 */

impl Cacheable for SurfaceAttributes {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        SurfaceAttributes {
            buffer: self.buffer.take(),
            buffer_delta: self.buffer_delta.take(),
            buffer_scale: self.buffer_scale,
            buffer_transform: self.buffer_transform,
            damage: std::mem::take(&mut self.damage),
            opaque_region: self.opaque_region.clone(),
            input_region: self.input_region.clone(),
            frame_callbacks: std::mem::take(&mut self.frame_callbacks),
            client_scale: self.client_scale,
        }
    }
    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        if self.buffer.is_some() {
            if let Some(BufferAssignment::NewBuffer(buffer)) =
                std::mem::replace(&mut into.buffer, self.buffer)
            {
                let new_buffer = into.buffer.as_ref().and_then(|b| match b {
                    BufferAssignment::Removed => None,
                    BufferAssignment::NewBuffer(buffer) => Some(buffer),
                });

                if Some(&buffer) != new_buffer {
                    buffer.release();
                }
            }
        }
        into.buffer_delta = self.buffer_delta;
        into.buffer_scale = self.buffer_scale;
        into.buffer_transform = self.buffer_transform;
        merge_damage(&mut into.damage, self.damage);
        into.opaque_region = self.opaque_region;
        into.input_region = self.input_region;
        merge_frame_callbacks(&mut into.frame_callbacks, self.frame_callbacks);
        into.client_scale = self.client_scale;
    }
}

impl SurfaceUserData {
    pub(crate) fn new<D: 'static>() -> Self {
        Self {
            inner: PrivateSurfaceData::new(),
            alive_tracker: Default::default(),
            user_state_type: (std::any::TypeId::of::<D>(), std::any::type_name::<D>()),
        }
    }

    #[cfg(test)]
    pub(crate) fn test_surface<D: Dispatch<WlSurface, Self> + 'static>(
        client: &wayland_server::Client,
        dh: &DisplayHandle,
    ) -> WlSurface {
        let surface = client
            .create_resource::<_, _, D>(dh, 1, Self::new::<D>())
            .unwrap();
        PrivateSurfaceData::init(&surface);
        surface
    }
}
