// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_drm_lease_device_v1` through a fake client
//!
//! A device is named by a `DrmNode`, and one cannot be made without a DRM card in the machine, so these
//! tests take the first card there is and return without checking anything on a machine with none. No
//! card is opened: the global points at a path that does not exist, and the devices of the pruning tests
//! are made from the server side.

use std::{os::unix::net::UnixStream, sync::Arc};

use wayland_server::{
    Display,
    backend::{ClientData, ClientId, DisconnectReason},
};

use super::*;
use crate::wayland::{
    buffer::raw_registry::{bind_words, parse_global},
    wire::{self, Message},
};

const DISPLAY: u32 = 1;
const DISPLAY_DELETE_ID: u16 = 1;
const GET_REGISTRY: u16 = 1;
const REGISTRY: u32 = 2;
const REGISTRY_BIND: u16 = 0;
const REGISTRY_GLOBAL: u16 = 0;
const DEVICE: u32 = 3;
const DEVICE_RELEASE: u16 = 1;
const DEVICE_DRM_FD: u16 = 0;
const DEVICE_DONE: u16 = 2;
const DEVICE_RELEASED: u16 = 3;
const INTERFACE: &str = "wp_drm_lease_device_v1";

struct NoClientData;

impl ClientData for NoClientData {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

struct LeaseState {
    lease: DrmLeaseState,
}

impl DrmLeaseHandler for LeaseState {
    fn drm_lease_state(&mut self, _node: DrmNode) -> &mut DrmLeaseState {
        &mut self.lease
    }

    fn lease_request(
        &mut self,
        _node: DrmNode,
        _request: DrmLeaseRequest,
    ) -> Result<DrmLeaseBuilder, LeaseRejected> {
        Err(LeaseRejected::default())
    }

    fn new_active_lease(&mut self, _node: DrmNode, _lease: DrmLease) {}

    fn lease_destroyed(&mut self, _node: DrmNode, _lease_id: u32) {}
}

crate::delegate_dispatch2!(LeaseState);

/// The first DRM card of the machine, if it has one
fn a_card() -> Option<DrmNode> {
    let node = (0..64).find_map(|minor| DrmNode::from_dev_id(rustix::fs::makedev(226, minor)).ok());
    if node.is_none() {
        tracing::warn!("no DRM card in this machine: nothing is checked");
    }
    node
}

/// A compositor with a lease global whose node cannot be opened, and one client
struct Lease {
    display: Display<LeaseState>,
    state: LeaseState,
    client: Client,
    peer: UnixStream,
}

impl Lease {
    fn new(node: DrmNode) -> Self {
        let display = Display::<LeaseState>::new().unwrap();
        let mut dh = display.handle();
        let data = DrmLeaseDeviceGlobalData {
            filter: Box::new(|_| true),
            path: PathBuf::from("/nonexistent/dri/card"),
            node,
        };
        let global = dh.create_global::<LeaseState, wp_drm_lease_device_v1::WpDrmLeaseDeviceV1, _>(1, data);
        let lease = DrmLeaseState {
            node,
            dh: dh.clone(),
            global: Some(global),
            connectors: Vec::new(),
            known_lease_devices: Vec::new(),
            active_leases: Vec::new(),
        };
        let (server_end, peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        let client = dh.insert_client(server_end, Arc::new(NoClientData)).unwrap();
        Self {
            display,
            state: LeaseState { lease },
            client,
            peer,
        }
    }

    fn send(&mut self, object: u32, opcode: u16, words: &[u32]) {
        wire::write(&self.peer, &wire::encode(object, opcode, words), &[]);
        self.display.dispatch_clients(&mut self.state).unwrap();
    }

    fn messages(&mut self) -> Vec<Message> {
        self.display.flush_clients().unwrap();
        wire::read_messages(&self.peer)
    }

    /// Binds the lease global as `DEVICE` through the registry, and returns what the compositor answers
    fn bind_device(&mut self) -> Vec<Message> {
        self.send(DISPLAY, GET_REGISTRY, &[REGISTRY]);
        let global = self
            .messages()
            .into_iter()
            .find_map(|message| match message {
                Message::Event { object, opcode, args }
                    if object == REGISTRY && opcode == REGISTRY_GLOBAL =>
                {
                    Some(parse_global(&args)).filter(|global| global.interface == INTERFACE)
                }
                _ => None,
            })
            .expect("the lease global is offered");
        self.send(
            REGISTRY,
            REGISTRY_BIND,
            &bind_words(global.name, INTERFACE, 1, DEVICE),
        );
        self.messages()
    }

    /// A device the way a bind that opened the node leaves it: tracked by the state
    fn tracked_device(&mut self) -> wp_drm_lease_device_v1::WpDrmLeaseDeviceV1 {
        let device = self
            .client
            .create_resource::<wp_drm_lease_device_v1::WpDrmLeaseDeviceV1, _, LeaseState>(
                &self.display.handle(),
                1,
                DrmLeaseDeviceData {
                    node: self.state.lease.node,
                },
            )
            .unwrap();
        self.state.lease.known_lease_devices.push(device.clone());
        device
    }
}

fn events_of_device(messages: &[Message]) -> Vec<u16> {
    wire::events_in(messages, DEVICE)
        .into_iter()
        .map(|(opcode, _)| opcode)
        .collect()
}

#[test]
fn a_bind_that_cannot_open_the_node_does_not_panic_and_announces_an_empty_device() {
    let Some(node) = a_card() else { return };
    let mut lease = Lease::new(node);

    let messages = lease.bind_device();

    assert_eq!(events_of_device(&messages), vec![DEVICE_DONE]);
    assert!(!events_of_device(&messages).contains(&DEVICE_DRM_FD));
    assert!(
        !wire::events_in(&messages, DISPLAY).contains(&(DISPLAY_DELETE_ID, vec![DEVICE])),
        "the device was destroyed inside the bind that made it"
    );
    assert!(lease.state.lease.known_lease_devices.is_empty());
}

#[test]
fn the_device_of_a_failed_bind_can_still_be_released_by_the_client() {
    let Some(node) = a_card() else { return };
    let mut lease = Lease::new(node);
    lease.bind_device();

    lease.send(DEVICE, DEVICE_RELEASE, &[]);

    assert_eq!(events_of_device(&lease.messages()), vec![DEVICE_RELEASED]);
}

#[test]
fn a_device_the_client_releases_is_forgotten() {
    let Some(node) = a_card() else { return };
    let mut lease = Lease::new(node);
    let device = lease.tracked_device();

    lease.send(device.id().protocol_id(), DEVICE_RELEASE, &[]);

    assert!(lease.state.lease.known_lease_devices.is_empty());
}

#[test]
fn the_devices_of_a_client_that_goes_away_are_forgotten() {
    let Some(node) = a_card() else { return };
    let mut lease = Lease::new(node);
    lease.tracked_device();
    lease.tracked_device();

    // the client closes its end, as it does when it dies
    lease.peer.shutdown(std::net::Shutdown::Both).unwrap();
    lease.display.dispatch_clients(&mut lease.state).unwrap();

    assert!(lease.state.lease.known_lease_devices.is_empty());
}
