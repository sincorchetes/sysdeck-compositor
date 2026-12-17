// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of what the compositor tells a client about an import

use std::os::fd::OwnedFd;

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};

use super::*;
use crate::wayland::buffer::raw_client::{Message, RawClient, RawState};

const FAILED: u16 = 1;

const INCOMPLETE: u32 = 3;
const INVALID_FORMAT: u32 = 4;
const INVALID_DIMENSIONS: u32 = 5;
const INVALID_WL_BUFFER: u32 = 7;

struct Scenario {
    client: RawClient,
    params: u32,
    notifier: ImportNotifier,
}

fn dmabuf() -> Dmabuf {
    let fd: OwnedFd = memfd_create("plane", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&fd, 4096).unwrap();
    let mut builder = Dmabuf::builder((16, 16), Fourcc::Argb8888, Modifier::Linear, DmabufFlags::empty());
    builder.add_plane(fd, 0, 64);
    builder.build().unwrap()
}

fn import(infallible: bool) -> Scenario {
    let client = RawClient::new();
    let data = DmabufParamsData {
        id: client.state().dmabuf_global.id,
        used: AtomicBool::new(true),
        formats: Arc::default(),
        modifier: Mutex::new(None),
        planes: Mutex::new(Vec::new()),
        node: Mutex::new(None),
    };
    let params = client
        .client
        .create_resource::<ZwpLinuxBufferParamsV1, _, RawState>(&client.handle(), 6, data)
        .unwrap();
    let buffer = if infallible {
        let buffer = client
            .client
            .create_resource::<WlBuffer, _, RawState>(&client.handle(), 1, dmabuf())
            .unwrap();
        Import::Infallible(buffer)
    } else {
        Import::Falliable
    };
    let params_id = RawClient::id_of(&params);
    let notifier = ImportNotifier::new(params, client.handle(), dmabuf(), buffer);
    Scenario {
        client,
        params: params_id,
        notifier,
    }
}

fn error_of(mut import: Scenario, tell: impl FnOnce(ImportNotifier)) -> Option<u32> {
    tell(import.notifier);
    let (object, code) = import.client.protocol_error()?;
    assert_eq!(object, import.params, "the error is posted on the params");
    Some(code)
}

#[test]
fn the_notifier_knows_the_client_that_imports() {
    let import = import(false);

    assert_eq!(import.notifier.client(), Some(import.client.client.clone()));
    import.notifier.failed();
}

#[test]
fn an_incomplete_buffer_is_a_protocol_error_in_the_params() {
    assert_eq!(
        error_of(import(false), ImportNotifier::incomplete),
        Some(INCOMPLETE)
    );
}

#[test]
fn a_buffer_with_invalid_dimensions_is_a_protocol_error_in_the_params() {
    assert_eq!(
        error_of(import(false), ImportNotifier::invalid_dimensions),
        Some(INVALID_DIMENSIONS)
    );
}

#[test]
fn a_buffer_with_an_invalid_format_is_a_protocol_error_in_the_params() {
    assert_eq!(
        error_of(import(false), ImportNotifier::invalid_format),
        Some(INVALID_FORMAT)
    );
}

#[test]
fn a_failed_import_of_a_create_request_is_told_with_the_failed_event() {
    let mut import = import(false);

    import.notifier.failed();

    let events: Vec<_> = import.client.messages();
    assert_eq!(
        events,
        vec![Message::Event {
            object: import.params,
            opcode: FAILED,
            args: Vec::new()
        }]
    );
}

#[test]
fn a_failed_import_of_a_create_immed_request_ends_the_client() {
    assert_eq!(
        error_of(import(true), ImportNotifier::failed),
        Some(INVALID_WL_BUFFER)
    );
}
