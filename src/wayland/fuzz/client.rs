// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A client that sends the requests of any object, with any arguments, in any order

use std::{
    collections::{BTreeMap, BTreeSet},
    os::{fd::AsFd, unix::net::UnixStream},
};

use wayland_server::{
    Client, Display,
    backend::protocol::{Interface, MessageDesc},
};

use super::{
    args::{self, Target},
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

struct Object {
    id: u32,
    interface: &'static Interface,
    version: u32,
}

pub(super) struct FuzzClient {
    display: Display<FuzzState>,
    state: FuzzState,
    client: Client,
    peer: UnixStream,
    globals: Vec<Global>,
    next_id: u32,
    /// How many connections the compositor has ended with an error, and the client started over
    pub(super) reconnections: usize,
    pub(super) requests: usize,
    /// The interfaces of every object the client has had, to tell how deep the run went
    pub(super) seen: BTreeSet<&'static str>,
    /// The protocol errors the compositor answered, by the request that earned them and the error code
    pub(super) errors: BTreeMap<String, usize>,
}

impl FuzzClient {
    pub(super) fn new() -> Self {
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
        for global in self.globals.clone() {
            if global.interface == "wl_compositor" {
                compositor = Some(self.next_id);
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

    #[cfg(test)]
    pub(super) fn interfaces_offered(&self) -> Vec<&str> {
        self.globals
            .iter()
            .map(|global| global.interface.as_str())
            .collect()
    }

    /// Binds the global of `interface` at its newest version and returns the id of the new object
    #[cfg(test)]
    pub(super) fn bind_global(&mut self, interface: &str) -> u32 {
        let global = self
            .globals
            .iter()
            .find(|global| global.interface == interface)
            .unwrap_or_else(|| panic!("{interface} is not offered"))
            .clone();
        let id = self.next_id;
        self.next_id += 1;
        let words = raw_registry::bind_words(global.name, interface, global.version, id);
        self.write(REGISTRY, REGISTRY_BIND, &words, &[]);
        id
    }

    /// Sends one request that makes an object and returns the id of the new object
    #[cfg(test)]
    pub(super) fn make(&mut self, object: u32, opcode: u16, before: &[u32], after: &[u32]) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let words: Vec<u32> = [before, &[id], after].concat();
        self.write(object, opcode, &words, &[]);
        id
    }

    /// The protocol error the compositor ended the connection with, if it did
    #[cfg(test)]
    pub(super) fn protocol_error(&mut self) -> Option<(u32, u32)> {
        self.read().into_iter().find_map(|message| match message {
            Message::ProtocolError { object, code } => Some((object, code)),
            Message::Event { .. } => None,
        })
    }

    fn write(&mut self, object: u32, opcode: u16, words: &[u32], fds: &[std::os::fd::OwnedFd]) {
        let borrowed: Vec<_> = fds.iter().map(AsFd::as_fd).collect();
        wire::write(&self.peer, &wire::encode(object, opcode, words), &borrowed);
        self.display.dispatch_clients(&mut self.state).unwrap();
        self.display.flush_clients().unwrap();
    }

    fn read(&mut self) -> Vec<Message> {
        self.display.flush_clients().unwrap();
        wire::read_messages(&self.peer)
    }

    /// The objects the compositor says this client has, or `None` once it has ended the connection
    fn objects(&self) -> Option<Vec<Object>> {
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
        let object = Self::choose(rng, &objects);
        let requests = object.interface.requests;
        if requests.is_empty() {
            return;
        }
        let opcode = Self::opcode(rng, object);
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

    /// The object to talk to: half of the time one that can make other objects, so that the run does not
    /// spend itself on the leaves of a long list of managers
    fn choose<'a>(rng: &mut Rng, objects: &'a [Object]) -> &'a Object {
        let makers: Vec<_> = objects
            .iter()
            .filter(|object| {
                object
                    .interface
                    .requests
                    .iter()
                    .any(|request| request.since <= object.version && request.child_interface.is_some())
            })
            .collect();
        if makers.is_empty() || rng.chance(2) {
            rng.pick(objects)
        } else {
            *rng.pick(&makers)
        }
    }

    /// The request to send: mostly one the object's version has, often one that makes a new object (the
    /// requests that reach deep need objects to work on), now and then any at all
    fn opcode(rng: &mut Rng, object: &Object) -> usize {
        let requests = object.interface.requests;
        let known: Vec<usize> = (0..requests.len())
            .filter(|at| requests[*at].since <= object.version)
            .collect();
        let making: Vec<usize> = known
            .iter()
            .copied()
            .filter(|at| requests[*at].child_interface.is_some())
            .collect();
        if rng.chance(10) || known.is_empty() {
            rng.below(requests.len())
        } else if !making.is_empty() && rng.chance(2) {
            *rng.pick(&making)
        } else {
            *rng.pick(&known)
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
