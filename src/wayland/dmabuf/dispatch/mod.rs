// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::{Arc, Mutex, atomic::AtomicBool};

use libc::dev_t;
use wayland_protocols::wp::linux_dmabuf::zv1::server::{
    zwp_linux_buffer_params_v1, zwp_linux_dmabuf_feedback_v1, zwp_linux_dmabuf_v1,
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, New, Resource, WEnum, backend::ClientId, protocol::wl_buffer,
};

use crate::{
    backend::allocator::dmabuf::{Dmabuf, MAX_PLANES, Plane},
    wayland::{
        Dispatch2, GlobalDispatch2, buffer::BufferHandler, compositor,
        dmabuf::SurfaceDmabufFeedbackStateInner,
    },
};

use super::{
    DmabufData, DmabufFeedbackData, DmabufGlobal, DmabufGlobalData, DmabufHandler, DmabufParamsData, Import,
    ImportNotifier, MAX_HELD_PLANE_FDS, Modifier, SurfaceDmabufFeedbackState,
};

mod dispatch_buffer;
mod dispatch_dmabuf;
mod dispatch_feedback;
mod dispatch_params;
