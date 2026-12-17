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
    io::{IoSlice, Read, Write},
    mem::MaybeUninit,
    os::{fd::BorrowedFd, unix::net::UnixStream},
    sync::Arc,
};

use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
use wayland_server::{
    Client, Display, DisplayHandle, Resource,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::wl_surface::WlSurface,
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
}

impl DmabufHandler for RawState {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }

    fn dmabuf_imported(&mut self, _global: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier) {
        self.imported_dmabufs += 1;
        self.imported_modifier = Some(Buffer::format(&dmabuf).modifier);
        let _ = notifier.successful::<RawState>();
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

/// What the server wrote to the client: an event, or the error that ends the connection
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Message {
    /// `wl_display.error`
    ProtocolError {
        object: u32,
        code: u32,
    },
    Event {
        object: u32,
        opcode: u16,
        args: Vec<u8>,
    },
}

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
        let size = 8 + 4 * words.len();
        let mut bytes = Vec::with_capacity(size);
        bytes.extend_from_slice(&object.to_ne_bytes());
        bytes.extend_from_slice(&((size as u32) << 16 | u32::from(opcode)).to_ne_bytes());
        for word in words {
            bytes.extend_from_slice(&word.to_ne_bytes());
        }
        if fds.is_empty() {
            // a client the compositor already ended with an error cannot be written to
            let _ = self.peer.write_all(&bytes);
        } else {
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(4))];
            let mut ancillary = SendAncillaryBuffer::new(&mut space);
            assert!(ancillary.push(SendAncillaryMessage::ScmRights(fds)));
            let _ = sendmsg(
                &self.peer,
                &[IoSlice::new(&bytes)],
                &mut ancillary,
                SendFlags::empty(),
            );
        }
        self.display.dispatch_clients(&mut self.state).unwrap();
        self.display.flush_clients().unwrap();
    }

    /// Everything the server has written since the last call
    pub(crate) fn messages(&mut self) -> Vec<Message> {
        self.display.flush_clients().unwrap();
        let mut raw = Vec::new();
        let _ = self.peer.read_to_end(&mut raw);
        let mut messages = Vec::new();
        let mut rest = raw.as_slice();
        while rest.len() >= 8 {
            let object = u32::from_ne_bytes(rest[0..4].try_into().unwrap());
            let word = u32::from_ne_bytes(rest[4..8].try_into().unwrap());
            let (size, opcode) = ((word >> 16) as usize, (word & 0xffff) as u16);
            if size < 8 || size > rest.len() {
                break;
            }
            let args = rest[8..size].to_vec();
            messages.push(if object == 1 && opcode == 0 {
                Message::ProtocolError {
                    object: u32::from_ne_bytes(args[0..4].try_into().unwrap()),
                    code: u32::from_ne_bytes(args[4..8].try_into().unwrap()),
                }
            } else {
                Message::Event { object, opcode, args }
            });
            rest = &rest[size..];
        }
        messages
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
