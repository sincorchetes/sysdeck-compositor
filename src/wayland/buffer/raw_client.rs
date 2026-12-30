// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A fake client that speaks the wire protocol by hand, for the tests of the protocols that take sizes,
//! counts and values from a client
//!
//! The objects the client talks to (the manager of a protocol, a surface) are made from the server side,
//! the way `wl_registry.bind` and `wl_compositor.create_surface` would have made them, and the requests
//! under test are written on the socket as the bytes a client would send. What the compositor answers
//! (a protocol error, an event) is read back from the socket.

use std::{
    os::{fd::BorrowedFd, unix::net::UnixStream},
    sync::Arc,
};

use wayland_server::{
    Client, Display, DisplayHandle, Resource,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface},
};

use crate::{
    backend::allocator::{Buffer, Format, Fourcc, Modifier, dmabuf::Dmabuf},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            CompositorClientState, CompositorHandler, CompositorState, SurfaceUserData, tree_init_for_tests,
        },
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        fractional_scale::{FractionalScaleHandler, FractionalScaleManagerState},
        single_pixel_buffer::SinglePixelBufferState,
        viewporter::ViewporterState,
        wire,
    },
};

#[derive(Default)]
struct RawClientData {
    compositor: CompositorClientState,
}

impl ClientData for RawClientData {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// The state of the compositor the fake client talks to
pub(crate) struct RawState {
    compositor: CompositorState,
    pub(crate) destroyed_buffers: usize,
    pub(crate) fractional_scales: usize,
    pub(crate) dmabuf: DmabufState,
    pub(crate) dmabuf_global: DmabufGlobal,
    pub(crate) imported_dmabufs: usize,
    /// The modifier of the last buffer the client asked to import
    pub(crate) imported_modifier: Option<Modifier>,
    /// The `wl_buffer` of the last dmabuf the compositor accepted
    pub(crate) imported_buffer: Option<WlBuffer>,
}

impl DmabufHandler for RawState {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }

    fn dmabuf_imported(&mut self, _global: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier) {
        self.imported_dmabufs += 1;
        self.imported_modifier = Some(Buffer::format(&dmabuf).modifier);
        self.imported_buffer = notifier.successful::<RawState>().ok();
    }
}

impl CompositorHandler for RawState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<RawClientData>().unwrap().compositor
    }

    fn commit(&mut self, _surface: &WlSurface) {}
}

impl BufferHandler for RawState {
    fn buffer_destroyed(&mut self, _buffer: &wayland_server::protocol::wl_buffer::WlBuffer) {
        self.destroyed_buffers += 1;
    }
}

impl FractionalScaleHandler for RawState {
    fn new_fractional_scale(&mut self, _surface: WlSurface) {
        self.fractional_scales += 1;
    }
}

crate::delegate_dispatch2!(RawState);

pub(crate) use crate::wayland::wire::Message;

pub(crate) struct RawClient {
    display: Display<RawState>,
    state: RawState,
    pub(crate) client: Client,
    peer: UnixStream,
}

impl RawClient {
    pub(crate) fn new() -> Self {
        let display = Display::<RawState>::new().unwrap();
        let mut handle = display.handle();
        let mut dmabuf = DmabufState::new();
        let dmabuf_global = dmabuf.create_global::<RawState>(
            &handle,
            [Format {
                code: Fourcc::Argb8888,
                modifier: Modifier::Linear,
            }],
        );
        // the globals a client can `bind` through the registry (they stay in the display after the states drop)
        ViewporterState::new::<RawState>(&handle);
        SinglePixelBufferState::new::<RawState>(&handle);
        FractionalScaleManagerState::new::<RawState>(&handle);
        let state = RawState {
            compositor: CompositorState::new::<RawState>(&handle),
            destroyed_buffers: 0,
            fractional_scales: 0,
            dmabuf,
            dmabuf_global,
            imported_dmabufs: 0,
            imported_modifier: None,
            imported_buffer: None,
        };
        let (server_end, peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        let client = handle
            .insert_client(server_end, Arc::new(RawClientData::default()))
            .unwrap();
        Self {
            display,
            state,
            client,
            peer,
        }
    }

    /// A second client of the same display, that never sends anything
    pub(crate) fn another_client(&self) -> Client {
        let (server_end, _peer) = UnixStream::pair().unwrap();
        self.handle()
            .insert_client(server_end, Arc::new(RawClientData::default()))
            .unwrap()
    }

    /// Closes the socket of the client and lets the server clean up after it
    pub(crate) fn disconnect(&mut self) {
        self.peer.shutdown(std::net::Shutdown::Both).unwrap();
        self.display.dispatch_clients(&mut self.state).unwrap();
        self.display.flush_clients().unwrap();
    }

    pub(crate) fn handle(&self) -> DisplayHandle {
        self.display.handle()
    }

    pub(crate) fn state(&self) -> &RawState {
        &self.state
    }

    pub(crate) fn state_mut(&mut self) -> &mut RawState {
        &mut self.state
    }

    /// A surface the way `wl_compositor.create_surface` leaves it
    pub(crate) fn surface(&self) -> WlSurface {
        let surface = self
            .client
            .create_resource::<WlSurface, SurfaceUserData, RawState>(
                &self.handle(),
                6,
                SurfaceUserData::new::<RawState>(),
            )
            .unwrap();
        tree_init_for_tests(&surface);
        surface
    }

    /// Writes one request: the object, its opcode and the 32-bit words of its arguments
    pub(crate) fn send(&mut self, object: u32, opcode: u16, words: &[u32]) {
        self.send_with_fds(object, opcode, words, &[]);
    }

    /// Writes one request that carries file descriptors, which travel apart from the words
    pub(crate) fn send_with_fds(&mut self, object: u32, opcode: u16, words: &[u32], fds: &[BorrowedFd<'_>]) {
        wire::write(&self.peer, &wire::encode(object, opcode, words), fds);
        self.display.dispatch_clients(&mut self.state).unwrap();
        self.display.flush_clients().unwrap();
    }

    /// Everything the server has written since the last call
    pub(crate) fn messages(&mut self) -> Vec<Message> {
        self.display.flush_clients().unwrap();
        wire::read_messages(&self.peer)
    }

    /// The protocol error the client was disconnected with, if any
    pub(crate) fn protocol_error(&mut self) -> Option<(u32, u32)> {
        self.messages().into_iter().find_map(|message| match message {
            Message::ProtocolError { object, code } => Some((object, code)),
            Message::Event { .. } => None,
        })
    }

    /// The id the client sees for a server-side resource
    pub(crate) fn id_of(resource: &impl Resource) -> u32 {
        resource.id().protocol_id()
    }
}

/// A 24.8 fixed-point number as it goes on the wire
pub(crate) fn fixed(value: f64) -> u32 {
    (value * 256.0) as i32 as u32
}
