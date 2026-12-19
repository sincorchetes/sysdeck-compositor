// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A client that sends the requests of any object, with any arguments, in any order

use std::{
    collections::{BTreeMap, BTreeSet},
    os::{fd::AsFd, unix::net::UnixStream},
};

use wayland_server::{Client, Display, backend::protocol::MessageDesc};

use super::{
    args::{self, Target},
    pick::{self, Object},
    rng::Rng,
    state::FuzzState,
};
use crate::wayland::{
    buffer::raw_registry::{self, Global},
    wire::{self, Message},
};

const DISPLAY: u32 = 1;
const GET_REGISTRY: u16 = 1;
const REGISTRY: u32 = 2;
const REGISTRY_BIND: u16 = 0;
const REGISTRY_GLOBAL: u16 = 0;
const CREATE_SURFACE: u16 = 0;
const SURFACES_AT_THE_START: usize = 8;
const CREATE_POOL: u16 = 0;
const CREATE_BUFFER: u16 = 0;
const POOL_SIZE: u32 = 8192;

pub(crate) struct FuzzClient {
    pub(super) display: Display<FuzzState>,
    pub(super) state: FuzzState,
    pub(super) client: Client,
    peer: UnixStream,
    pub(super) globals: Vec<Global>,
    pub(super) next_id: u32,
    /// How many connections the compositor has ended with an error, and the client started over
    pub(super) reconnections: usize,
    pub(super) requests: usize,
    /// The interfaces of every object the client has had, to tell how deep the run went
    pub(super) seen: BTreeSet<&'static str>,
    /// The protocol errors the compositor answered, by the request that earned them and the error code
    pub(super) errors: BTreeMap<String, usize>,
    /// The (object, code) of every protocol error read since the connection began, so that a test that reads
    /// the messages before asking still finds it
    pub(super) protocol_errors: Vec<(u32, u32)>,
}

impl FuzzClient {
    pub(crate) fn new() -> Self {
        let display = Display::<FuzzState>::new().unwrap();
        let mut handle = display.handle();
        let state = FuzzState::new(&handle);
        let (server_end, peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        let client = handle
            .insert_client(server_end, FuzzState::client_data())
            .unwrap();
        let mut fuzz = Self {
            display,
            state,
            client,
            peer,
            globals: Vec::new(),
            next_id: REGISTRY + 1,
            reconnections: 0,
            requests: 0,
            seen: BTreeSet::new(),
            errors: BTreeMap::new(),
            protocol_errors: Vec::new(),
        };
        fuzz.write(DISPLAY, GET_REGISTRY, &[REGISTRY], &[]);
        fuzz.globals = fuzz
            .read()
            .into_iter()
            .filter_map(|message| match message {
                Message::Event { object, opcode, args }
                    if object == REGISTRY && opcode == REGISTRY_GLOBAL =>
                {
                    Some(raw_registry::parse_global(&args))
                }
                _ => None,
            })
            .collect();
        fuzz.bind_every_global();
        fuzz
    }

    /// Binds each global the compositor offers, at its newest version, so a run starts with the managers
    fn bind_every_global(&mut self) {
        let mut compositor = None;
        let mut shm = None;
        for global in self.globals.clone() {
            match global.interface.as_str() {
                "wl_compositor" => compositor = Some(self.next_id),
                "wl_shm" => shm = Some(self.next_id),
                _ => {}
            }
            let words =
                raw_registry::bind_words(global.name, &global.interface, global.version, self.next_id);
            self.next_id += 1;
            self.write(REGISTRY, REGISTRY_BIND, &words, &[]);
        }
        // the requests that take a surface need several, and each protocol allows one extension per surface
        if let Some(compositor) = compositor {
            for _ in 0..SURFACES_AT_THE_START {
                self.write(compositor, CREATE_SURFACE, &[self.next_id], &[]);
                self.next_id += 1;
            }
        }
        if let Some(shm) = shm {
            self.seed_buffers(shm);
        }
    }

    /// Makes a pool and two buffers that are valid, because a surface only gets as far as its pixels
    /// when a request names a buffer that exists, and a random size and stride seldom make one
    fn seed_buffers(&mut self, shm: u32) {
        let Ok(file) = tempfile::tempfile() else { return };
        if file.set_len(POOL_SIZE as u64).is_err() {
            return;
        }
        let pool = self.next_id;
        self.next_id += 1;
        self.write(
            shm,
            CREATE_POOL,
            &[pool, POOL_SIZE],
            &[std::os::fd::OwnedFd::from(file)],
        );
        for offset in [0, POOL_SIZE / 2] {
            let buffer = self.next_id;
            self.next_id += 1;
            // 16 by 16 pixels of 4 bytes, in the format 0 (argb8888)
            self.write(pool, CREATE_BUFFER, &[buffer, offset, 16, 16, 64, 0], &[]);
        }
    }

    /// Starts over with a new connection, after the compositor ended this one
    fn reconnect(&mut self) {
        let reconnections = self.reconnections + 1;
        let requests = self.requests;
        let seen = std::mem::take(&mut self.seen);
        let errors = std::mem::take(&mut self.errors);
        *self = Self::new();
        self.reconnections = reconnections;
        self.requests = requests;
        self.seen = seen;
        self.errors = errors;
    }

    /// The client closes its end of the connection, as it does when it dies
    #[cfg(test)]
    pub(crate) fn disconnect(&mut self) {
        self.peer.shutdown(std::net::Shutdown::Both).unwrap();
        self.display.dispatch_clients(&mut self.state).unwrap();
    }

    pub(super) fn write(&mut self, object: u32, opcode: u16, words: &[u32], fds: &[std::os::fd::OwnedFd]) {
        let borrowed: Vec<_> = fds.iter().map(AsFd::as_fd).collect();
        wire::write(&self.peer, &wire::encode(object, opcode, words), &borrowed);
        self.display.dispatch_clients(&mut self.state).unwrap();
        self.display.flush_clients().unwrap();
    }

    pub(super) fn read(&mut self) -> Vec<Message> {
        self.display.flush_clients().unwrap();
        let messages = wire::read_messages(&self.peer);
        self.protocol_errors
            .extend(messages.iter().filter_map(|message| match message {
                Message::ProtocolError { object, code } => Some((*object, *code)),
                Message::Event { .. } => None,
            }));
        messages
    }

    /// The objects the compositor says this client has, or `None` once it has ended the connection
    pub(super) fn objects(&self) -> Option<Vec<Object>> {
        let handle = self.display.handle();
        let backend = handle.backend_handle();
        let mut ids = Vec::new();
        backend
            .with_all_objects_for(self.client.id(), |id| ids.push(id))
            .ok()?;
        Some(
            ids.into_iter()
                .filter_map(|id| backend.object_info(id).ok())
                .filter(|info| info.id < 0xff00_0000)
                .map(|info| Object {
                    id: info.id,
                    interface: info.interface,
                    version: info.version,
                })
                .collect(),
        )
    }

    /// Sends one request chosen by `rng`
    pub(super) fn step(&mut self, rng: &mut Rng) {
        let Some(objects) = self.objects().filter(|objects| !objects.is_empty()) else {
            self.reconnect();
            return;
        };
        self.seen
            .extend(objects.iter().map(|object| object.interface.name));
        if rng.chance(12) {
            self.requests += 1;
            self.show(rng);
            self.read();
            return;
        }
        let object = pick::choose(rng, &objects);
        let requests = object.interface.requests;
        if requests.is_empty() {
            return;
        }
        let opcode = pick::opcode(rng, object);
        self.requests += 1;

        if object.id == REGISTRY && opcode == usize::from(REGISTRY_BIND) {
            self.bind(rng);
        } else {
            self.request(rng, object, &requests[opcode], opcode as u16, &objects);
        }
        let sent = format!("{}.{}", object.interface.name, requests[opcode].name);
        for message in self.read() {
            if let Message::ProtocolError { code, .. } = message {
                *self.errors.entry(format!("{sent} -> {code}")).or_default() += 1;
            }
        }
    }

    fn request(
        &mut self,
        rng: &mut Rng,
        object: &Object,
        message: &MessageDesc,
        opcode: u16,
        all: &[Object],
    ) {
        let targets: Vec<_> = all
            .iter()
            .map(|object| Target {
                id: object.id,
                interface: object.interface.name,
            })
            .collect();
        let built = args::build(rng, message, &targets, self.next_id);
        if built.new_id {
            self.next_id += 1;
        }
        self.write(object.id, opcode, &built.words, &built.fds);
    }

    /// `wl_registry.bind` of one of the globals the compositor offers, or of one it does not
    fn bind(&mut self, rng: &mut Rng) {
        if self.globals.is_empty() {
            return;
        }
        let global = rng.pick(&self.globals).clone();
        let name = if rng.chance(20) {
            args::number(rng)
        } else {
            global.name
        };
        let interface = if rng.chance(20) {
            "wl_nothing"
        } else {
            global.interface.as_str()
        };
        let version = if rng.chance(5) {
            args::number(rng)
        } else {
            1 + rng.below(global.version as usize) as u32
        };
        let words = raw_registry::bind_words(name, interface, version, self.next_id);
        self.next_id += 1;
        self.write(REGISTRY, REGISTRY_BIND, &words, &[]);
    }
}
