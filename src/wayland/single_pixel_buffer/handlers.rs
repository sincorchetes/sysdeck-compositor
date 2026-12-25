// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use crate::wayland::{Dispatch2, GlobalData, GlobalDispatch2, buffer::BufferHandler};

use super::SinglePixelBufferUserData;
use wayland_protocols::wp::single_pixel_buffer::v1::server::wp_single_pixel_buffer_manager_v1::{
    self, WpSinglePixelBufferManagerV1,
};
use wayland_server::{
    DataInit, Dispatch, DisplayHandle, New,
    protocol::wl_buffer::{self, WlBuffer},
};

impl<D> GlobalDispatch2<WpSinglePixelBufferManagerV1, D> for GlobalData
where
    D: Dispatch<WpSinglePixelBufferManagerV1, GlobalData>,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _dh: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: New<WpSinglePixelBufferManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}

impl<D> Dispatch2<WpSinglePixelBufferManagerV1, D> for GlobalData
where
    D: Dispatch<WlBuffer, SinglePixelBufferUserData>,
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        _manager: &WpSinglePixelBufferManagerV1,
        request: wp_single_pixel_buffer_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        // `destroy` is a destructor: the backend ends the object, nothing is left to do. The enum
        // may grow with the protocol; whatever else comes is ignored, never a panic.
        if let wp_single_pixel_buffer_manager_v1::Request::CreateU32RgbaBuffer {
            id: buffer,
            r,
            g,
            b,
            a,
        } = request
        {
            data_init.init(buffer, SinglePixelBufferUserData { r, g, b, a });
        }
    }
}

impl<D> Dispatch2<WlBuffer, D> for SinglePixelBufferUserData
where
    D: BufferHandler,
{
    fn request(
        &self,
        data: &mut D,
        _client: &wayland_server::Client,
        buffer: &wl_buffer::WlBuffer,
        request: wl_buffer::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        // The enum may grow with the protocol; anything else is ignored, never a panic.
        if let wl_buffer::Request::Destroy = request {
            data.buffer_destroyed(buffer);
        }
    }
}
