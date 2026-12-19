// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A compositor with only the shm global, and a client that talks to it in the wire format

use std::{
    io::{IoSlice, Read, Write},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::Arc,
};

use rustix::{
    fs::{MemfdFlags, ftruncate, memfd_create},
    net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg},
};
use wayland_server::{
    Client, Display,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::{
        wl_buffer::WlBuffer,
        wl_shm::{self, Format},
        wl_shm_pool::WlShmPool,
    },
};

use crate::wayland::{
    buffer::BufferHandler,
    shm::{BufferData, ShmHandler, ShmState, with_buffer_contents},
};

const WL_DISPLAY: u32 = 1;
const REGISTRY: u32 = 2;
const SHM: u32 = 3;
const FIRST_FREE_ID: u32 = 4;

struct NoClientData;

impl ClientData for NoClientData {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// What the handlers told the compositor
#[derive(Default)]
pub(super) struct Calls {
    pub(super) pools_created: usize,
    pub(super) pools_destroyed: usize,
    pub(super) buffers_destroyed: usize,
    pub(super) buffers: Vec<WlBuffer>,
}

pub(super) struct ShmTestState {
    shm: ShmState,
    pub(super) calls: Calls,
}

impl ShmHandler for ShmTestState {
    fn shm_state(&self) -> &ShmState {
        &self.shm
    }

    fn pool_created(&mut self, _pool: &WlShmPool) {
        self.calls.pools_created += 1;
    }

    fn pool_destroyed(&mut self, _pool: &WlShmPool) {
        self.calls.pools_destroyed += 1;
    }

    fn shm_buffer_created(&mut self, buffer: &WlBuffer) {
        self.calls.buffers.push(buffer.clone());
    }
}

impl BufferHandler for ShmTestState {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {
        self.calls.buffers_destroyed += 1;
    }
}

crate::delegate_dispatch2!(ShmTestState);

/// An error the compositor sent to the client with `wl_display.error`
#[derive(Debug)]
pub(super) struct ProtocolError {
    pub(super) object: u32,
    pub(super) code: u32,
    pub(super) message: String,
}

/// A file of `size` bytes in memory, as a client makes for a pool
pub(super) fn memory_file(size: usize) -> OwnedFd {
    let file = memfd_create("shm-handlers-test", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, size as u64).unwrap();
    file
}

/// A server with the shm global, a client bound to it, and the ids the client has used
pub(super) struct Harness {
    display: Display<ShmTestState>,
    pub(super) state: ShmTestState,
    _client: Client,
    stream: UnixStream,
    next_id: u32,
    pub(super) formats: Vec<u32>,
    error: Option<ProtocolError>,
}

impl Harness {
    pub(super) fn new() -> Self {
        Self::with_formats([])
    }

    /// The compositor changes the formats the global offers
    pub(super) fn update_formats(&mut self, formats: impl IntoIterator<Item = Format>) {
        self.state.shm.update_formats(formats);
    }

    pub(super) fn with_formats(extra: impl IntoIterator<Item = Format>) -> Self {
        let display = Display::<ShmTestState>::new().unwrap();
        let mut handle = display.handle();
        let shm = ShmState::new::<ShmTestState>(&handle, extra);
        let (server_end, stream) = UnixStream::pair().unwrap();
        stream.set_nonblocking(true).unwrap();
        let client = handle.insert_client(server_end, Arc::new(NoClientData)).unwrap();
        let mut harness = Self {
            display,
            state: ShmTestState {
                shm,
                calls: Calls::default(),
            },
            _client: client,
            stream,
            next_id: FIRST_FREE_ID,
            formats: Vec::new(),
            error: None,
        };
        harness.send(WL_DISPLAY, 1, &REGISTRY.to_ne_bytes());
        harness.send(REGISTRY, 0, &bind_shm_body());
        harness.roundtrip();
        harness
    }

    /// Sends a request; `fd` travels with it
    fn send_with_fd(&mut self, object: u32, opcode: u16, body: &[u8], fd: Option<&OwnedFd>) {
        let mut message = object.to_ne_bytes().to_vec();
        message.extend((((8 + body.len() as u32) << 16) | opcode as u32).to_ne_bytes());
        message.extend(body);
        let Some(fd) = fd else {
            let _ = self.stream.write_all(&message);
            return;
        };
        let fds = [fd.as_fd()];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        assert!(control.push(SendAncillaryMessage::ScmRights(&fds)));
        sendmsg(
            &self.stream,
            &[IoSlice::new(&message)],
            &mut control,
            SendFlags::empty(),
        )
        .unwrap();
    }

    fn send(&mut self, object: u32, opcode: u16, body: &[u8]) {
        self.send_with_fd(object, opcode, body, None);
    }

    fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Lets the compositor handle what the client sent, and reads what it answered
    pub(super) fn roundtrip(&mut self) {
        self.display.dispatch_clients(&mut self.state).unwrap();
        self.display.flush_clients().unwrap();
        let mut received = Vec::new();
        let _ = self.stream.read_to_end(&mut received);
        let mut rest = &received[..];
        while rest.len() >= 8 {
            let object = u32::from_ne_bytes(rest[0..4].try_into().unwrap());
            let word = u32::from_ne_bytes(rest[4..8].try_into().unwrap());
            let (opcode, size) = ((word & 0xffff) as u16, (word >> 16) as usize);
            let body = &rest[8..size];
            rest = &rest[size..];
            match (object, opcode) {
                (WL_DISPLAY, 0) => self.error = Some(parse_error(body)),
                (SHM, 0) => self
                    .formats
                    .push(u32::from_ne_bytes(body[0..4].try_into().unwrap())),
                _ => {}
            }
        }
    }

    /// The error that ended the client, if one did
    pub(super) fn error(&self) -> Option<&ProtocolError> {
        self.error.as_ref()
    }

    /// `wl_shm.create_pool` with a new id, which is returned
    pub(super) fn create_pool(&mut self, file: &OwnedFd, size: i32) -> u32 {
        let pool = self.new_id();
        let mut body = pool.to_ne_bytes().to_vec();
        body.extend(size.to_ne_bytes());
        self.send_with_fd(SHM, 0, &body, Some(file));
        self.roundtrip();
        pool
    }

    /// A pool over a new file of `size` bytes
    pub(super) fn pool_of(&mut self, size: usize) -> u32 {
        self.create_pool(&memory_file(size), size as i32)
    }

    /// `wl_shm.release`
    pub(super) fn release_shm(&mut self) {
        self.send(SHM, 1, &[]);
        self.roundtrip();
    }

    /// `wl_shm_pool.create_buffer`; the id of the new buffer is returned
    pub(super) fn create_buffer(&mut self, pool: u32, geometry: [i32; 4], format: u32) -> u32 {
        let [offset, width, height, stride] = geometry;
        let buffer = self.new_id();
        let mut body = buffer.to_ne_bytes().to_vec();
        for value in [offset, width, height, stride] {
            body.extend(value.to_ne_bytes());
        }
        body.extend(format.to_ne_bytes());
        self.send(pool, 0, &body);
        self.roundtrip();
        buffer
    }

    /// `wl_shm_pool.resize`
    pub(super) fn resize_pool(&mut self, pool: u32, size: i32) {
        self.send(pool, 2, &size.to_ne_bytes());
        self.roundtrip();
    }

    /// `wl_shm_pool.destroy`
    pub(super) fn destroy_pool(&mut self, pool: u32) {
        self.send(pool, 1, &[]);
        self.roundtrip();
    }

    /// `wl_buffer.destroy`
    pub(super) fn destroy_buffer(&mut self, buffer: u32) {
        self.send(buffer, 0, &[]);
        self.roundtrip();
    }

    /// The client goes away; what the compositor was told is returned
    pub(super) fn disconnect(mut self) -> ShmTestState {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
        self.display.dispatch_clients(&mut self.state).unwrap();
        self.state
    }
}

/// The metadata and the size of the memory of a buffer the compositor holds
pub(super) fn contents_of(buffer: &WlBuffer) -> (BufferData, usize) {
    with_buffer_contents(buffer, |_, len, data| (data, len)).unwrap()
}

fn bind_shm_body() -> Vec<u8> {
    let interface = b"wl_shm\0";
    let mut body = 1u32.to_ne_bytes().to_vec();
    body.extend((interface.len() as u32).to_ne_bytes());
    body.extend(interface);
    body.resize(body.len().next_multiple_of(4), 0);
    body.extend(2u32.to_ne_bytes());
    body.extend(SHM.to_ne_bytes());
    body
}

fn parse_error(body: &[u8]) -> ProtocolError {
    let word = |at: usize| u32::from_ne_bytes(body[at..at + 4].try_into().unwrap());
    let length = word(8) as usize;
    ProtocolError {
        object: word(0),
        code: word(4),
        message: String::from_utf8_lossy(&body[12..12 + length.saturating_sub(1)]).into_owned(),
    }
}

pub(super) const INVALID_FORMAT: u32 = wl_shm::Error::InvalidFormat as u32;
pub(super) const INVALID_STRIDE: u32 = wl_shm::Error::InvalidStride as u32;
pub(super) const INVALID_FD: u32 = wl_shm::Error::InvalidFd as u32;
pub(super) const ARGB8888: u32 = Format::Argb8888 as u32;
pub(super) const RGB565: u32 = Format::Rgb565 as u32;
