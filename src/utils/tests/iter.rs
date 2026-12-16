// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
};

use wayland_server::{
    Client, DisplayHandle, Resource, Weak,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::wl_surface::WlSurface,
};

use crate::{
    utils::iter::{new_locked_obj_iter, new_locked_obj_iter_from_vec},
    wayland::{
        compositor::SurfaceUserData,
        test_support::{TestServer, TestState},
    },
};

struct Data;

impl ClientData for Data {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

fn another_client(server: &TestServer) -> (Client, UnixStream) {
    let (ours, peer) = UnixStream::pair().unwrap();
    let client = server.handle().insert_client(ours, Arc::new(Data)).unwrap();
    (client, peer)
}

fn surface_of(client: &Client, handle: &DisplayHandle) -> WlSurface {
    client
        .create_resource::<WlSurface, SurfaceUserData, TestState>(
            handle,
            6,
            SurfaceUserData::new::<TestState>(),
        )
        .unwrap()
}

#[test]
fn only_the_objects_of_the_asked_client_are_given() {
    let server = TestServer::new();
    let (other, _peer) = another_client(&server);
    let handle = server.handle();

    let mine = [server.surface(), server.surface()];
    let theirs = surface_of(&other, &handle);
    let objects = Mutex::new(vec![mine[0].downgrade(), theirs.downgrade(), mine[1].downgrade()]);

    let found: Vec<WlSurface> =
        new_locked_obj_iter_from_vec(objects.lock().unwrap(), server.client.id()).collect();
    assert_eq!(found, mine);

    let found: Vec<WlSurface> = new_locked_obj_iter_from_vec(objects.lock().unwrap(), other.id()).collect();
    assert_eq!(found, [theirs]);
}

#[test]
fn a_client_without_objects_gets_an_empty_iterator() {
    let server = TestServer::new();
    let (other, _peer) = another_client(&server);
    let objects = Mutex::new(vec![server.surface().downgrade()]);

    assert_eq!(
        new_locked_obj_iter_from_vec(objects.lock().unwrap(), other.id()).count(),
        0
    );
    let empty: Mutex<Vec<Weak<WlSurface>>> = Mutex::new(Vec::new());
    assert_eq!(
        new_locked_obj_iter_from_vec(empty.lock().unwrap(), other.id()).count(),
        0
    );
}

#[test]
fn the_objects_can_be_found_in_a_structure_behind_the_lock() {
    struct Instances {
        surfaces: Vec<Weak<WlSurface>>,
    }

    let server = TestServer::new();
    let surface = server.surface();
    let instances = Mutex::new(Instances {
        surfaces: vec![surface.downgrade()],
    });

    let found: Vec<WlSurface> = new_locked_obj_iter(instances.lock().unwrap(), server.client.id(), |inner| {
        inner.surfaces.iter()
    })
    .collect();
    assert_eq!(found, [surface]);
}

#[test]
fn the_lock_is_held_while_the_iterator_lives() {
    let server = TestServer::new();
    let objects = Mutex::new(vec![server.surface().downgrade()]);

    let iterator = new_locked_obj_iter_from_vec(objects.lock().unwrap(), server.client.id());
    assert!(objects.try_lock().is_err());
    drop(iterator);
    assert!(objects.try_lock().is_ok());
}
