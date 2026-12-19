// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_linux_drm_syncobj_manager_v1` through a fake client, with a real render node behind it

use std::os::fd::OwnedFd;

use super::test_device::{ClientTimeline, gpu};
use crate::{backend::drm::DrmDeviceFd, wayland::fuzz::client::FuzzClient};

mod commit;
mod manager;
mod points;

const MANAGER: &str = "wp_linux_drm_syncobj_manager_v1";

// the opcodes of the requests
const DESTROY: u16 = 0;
const GET_SURFACE: u16 = 1;
const IMPORT_TIMELINE: u16 = 2;
const SET_ACQUIRE_POINT: u16 = 1;
const SET_RELEASE_POINT: u16 = 2;
const SURFACE_ATTACH: u16 = 1;
const SURFACE_COMMIT: u16 = 6;

// the codes of the errors
const SURFACE_EXISTS: u32 = 0;
const INVALID_TIMELINE: u32 = 1;
const UNSUPPORTED_BUFFER: u32 = 2;
const NO_BUFFER: u32 = 3;
const NO_ACQUIRE_POINT: u32 = 4;
const NO_RELEASE_POINT: u32 = 5;
const CONFLICTING_POINTS: u32 = 6;

/// A client of the compositor that imports timelines with `device`
struct Syncobj {
    client: FuzzClient,
    manager: u32,
}

impl Syncobj {
    fn new(device: DrmDeviceFd) -> Self {
        let mut client = FuzzClient::new();
        client.use_syncobj_device(device);
        let manager = client.objects_of(MANAGER)[0];
        Self { client, manager }
    }

    /// Imports a timeline the client made; returns its id and the client's side of it
    fn timeline(&mut self) -> (u32, ClientTimeline) {
        let made = ClientTimeline::new();
        let id = self.import(made.fd());
        (id, made)
    }

    fn import(&mut self, fd: OwnedFd) -> u32 {
        self.client
            .make_with_fds(self.manager, IMPORT_TIMELINE, &[], &[], &[fd])
    }

    /// A surface and its syncobj surface
    fn surface(&mut self) -> (u32, u32) {
        let surface = self.client.new_surface();
        let syncobj_surface = self.client.make(self.manager, GET_SURFACE, &[], &[surface]);
        (surface, syncobj_surface)
    }

    fn set_acquire(&mut self, syncobj_surface: u32, timeline: u32, point: u64) {
        self.set(syncobj_surface, SET_ACQUIRE_POINT, timeline, point);
    }

    fn set_release(&mut self, syncobj_surface: u32, timeline: u32, point: u64) {
        self.set(syncobj_surface, SET_RELEASE_POINT, timeline, point);
    }

    fn set(&mut self, syncobj_surface: u32, opcode: u16, timeline: u32, point: u64) {
        self.client.send(
            syncobj_surface,
            opcode,
            &[timeline, (point >> 32) as u32, point as u32],
        );
    }

    /// Attaches the first buffer the client has, a shm one, and commits
    fn attach_and_commit(&mut self, surface: u32) {
        let buffer = self.client.objects_of("wl_buffer")[0];
        self.client.send(surface, SURFACE_ATTACH, &[buffer, 0, 0]);
        self.commit(surface);
    }

    fn commit(&mut self, surface: u32) {
        self.client.send(surface, SURFACE_COMMIT, &[]);
    }
}
