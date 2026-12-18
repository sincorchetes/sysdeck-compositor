// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ext_image_copy_capture_v1` through a fake client: the requests a client sends and the events it gets

use std::os::fd::OwnedFd;

use crate::wayland::{fuzz::client::FuzzClient, wire::Message};

mod compositor_api;
mod compositor_frames;
mod constraints;
mod cursor;
mod cursor_api;
mod frame_requests;
mod frame_results;
mod session;

pub(super) const ARGB8888: u32 = 0;
pub(super) const XRGB8888: u32 = 1;

// the opcodes of the requests
const CREATE_SOURCE: u16 = 0;
const CREATE_SESSION: u16 = 0;
const CREATE_POINTER_CURSOR_SESSION: u16 = 1;
const CREATE_FRAME: u16 = 0;
const ATTACH_BUFFER: u16 = 1;
const DAMAGE_BUFFER: u16 = 2;
const CAPTURE: u16 = 3;
const FRAME_DESTROY: u16 = 0;
const GET_CAPTURE_SESSION: u16 = 1;

// the opcodes of the events of a session and of a frame
pub(super) const BUFFER_SIZE: u16 = 0;
pub(super) const SHM_FORMAT: u16 = 1;
pub(super) const DONE: u16 = 4;
pub(super) const STOPPED: u16 = 5;
pub(super) const TRANSFORM: u16 = 0;
pub(super) const DAMAGE: u16 = 1;
pub(super) const PRESENTATION_TIME: u16 = 2;
pub(super) const READY: u16 = 3;
pub(super) const FAILED: u16 = 4;

pub(super) const BUFFER_CONSTRAINTS: u32 = 1;
pub(super) const UNKNOWN: u32 = 0;
pub(super) const STOPPED_REASON: u32 = 2;

/// A client with a session that captures an output, whose compositor asks for 64 by 64 pixels in argb8888
pub(super) struct Capture {
    pub(super) client: FuzzClient,
    pub(super) session: u32,
    source: u32,
}

impl Capture {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let sources = client.objects_of("ext_output_image_capture_source_manager_v1")[0];
        let output = client.objects_of("wl_output")[0];
        let manager = client.objects_of("ext_image_copy_capture_manager_v1")[0];
        let source = client.make(sources, CREATE_SOURCE, &[], &[output]);
        let session = client.make(manager, CREATE_SESSION, &[], &[source, 0]);
        Self {
            client,
            session,
            source,
        }
    }

    /// The events an object got since the last call, as (opcode, the words of its arguments)
    pub(super) fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    pub(super) fn create_frame(&mut self) -> u32 {
        self.client.make(self.session, CREATE_FRAME, &[], &[])
    }

    pub(super) fn attach(&mut self, frame: u32, buffer: u32) {
        self.client.send(frame, ATTACH_BUFFER, &[buffer]);
    }

    pub(super) fn damage(&mut self, frame: u32, x: i32, y: i32, width: i32, height: i32) {
        self.client.send(
            frame,
            DAMAGE_BUFFER,
            &[x as u32, y as u32, width as u32, height as u32],
        );
    }

    pub(super) fn capture(&mut self, frame: u32) {
        self.client.send(frame, CAPTURE, &[]);
    }

    pub(super) fn destroy_frame(&mut self, frame: u32) {
        self.client.send(frame, FRAME_DESTROY, &[]);
    }

    /// A shm buffer of `width` by `height` pixels of 4 bytes, in `format`
    pub(super) fn buffer(&mut self, width: i32, height: i32, format: u32) -> u32 {
        let shm = self.client.objects_of("wl_shm")[0];
        let size = (width * height * 4) as u32;
        let file = tempfile::tempfile().unwrap();
        file.set_len(u64::from(size)).unwrap();
        let pool = self
            .client
            .make_with_fds(shm, 0, &[], &[size], &[OwnedFd::from(file)]);
        self.client.make(
            pool,
            0,
            &[],
            &[0, width as u32, height as u32, (width * 4) as u32, format],
        )
    }

    /// A frame with a buffer of the size the compositor asks for
    pub(super) fn frame_with_buffer(&mut self) -> (u32, u32) {
        let frame = self.create_frame();
        let buffer = self.buffer(64, 64, ARGB8888);
        self.attach(frame, buffer);
        (frame, buffer)
    }

    pub(super) fn source(&self) -> u32 {
        self.source
    }

    /// A cursor session of the source, for the first pointer the client has
    pub(super) fn cursor_session(&mut self) -> u32 {
        let manager = self.client.objects_of("ext_image_copy_capture_manager_v1")[0];
        let seat = self.client.objects_of("wl_seat")[0];
        let pointer = self.client.make(seat, 0, &[], &[]);
        self.client.make(
            manager,
            CREATE_POINTER_CURSOR_SESSION,
            &[],
            &[self.source, pointer],
        )
    }

    /// The capture session of a cursor session
    pub(super) fn capture_session_of(&mut self, cursor_session: u32) -> u32 {
        self.client.make(cursor_session, GET_CAPTURE_SESSION, &[], &[])
    }
}

/// The 32-bit words of the arguments of an event
fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|word| u32::from_ne_bytes(word.try_into().unwrap()))
        .collect()
}

/// The events of one object among some messages
pub(super) fn events_in(messages: &[Message], object: u32) -> Vec<(u16, Vec<u32>)> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Event {
                object: id,
                opcode,
                args,
            } if *id == object => Some((*opcode, words(args))),
            _ => None,
        })
        .collect()
}
