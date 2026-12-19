// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_security_context_manager_v1` through a fake client

use std::os::{
    fd::OwnedFd,
    unix::net::{UnixListener, UnixStream},
};

use crate::wayland::{fuzz::client::FuzzClient, wire::string_words};

const MANAGER_DESTROY: u16 = 0;
const CREATE_LISTENER: u16 = 1;
const CONTEXT_DESTROY: u16 = 0;
const SET_SANDBOX_ENGINE: u16 = 1;
const SET_APP_ID: u16 = 2;
const SET_INSTANCE_ID: u16 = 3;
const COMMIT: u16 = 4;
const INVALID_LISTEN_FD: u32 = 1;
const ALREADY_USED: u32 = 1;
const ALREADY_SET: u32 = 2;

struct Sandboxed {
    client: FuzzClient,
    manager: u32,
    /// Keeps the socket file of the listener until the test ends
    _directory: tempfile::TempDir,
}

fn listening() -> (tempfile::TempDir, OwnedFd) {
    let directory = tempfile::tempdir().unwrap();
    let listener = UnixListener::bind(directory.path().join("socket")).unwrap();
    (directory, OwnedFd::from(listener))
}

fn closing() -> OwnedFd {
    let (one, _other) = UnixStream::pair().unwrap();
    OwnedFd::from(one)
}

impl Sandboxed {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let manager = client.objects_of("wp_security_context_manager_v1")[0];
        client.messages();
        Self {
            client,
            manager,
            _directory: tempfile::tempdir().unwrap(),
        }
    }

    /// A context with a listening socket
    fn context(&mut self) -> u32 {
        let (directory, listener) = listening();
        self._directory = directory;
        let context =
            self.client
                .make_with_fds(self.manager, CREATE_LISTENER, &[], &[], &[listener, closing()]);
        self.client.messages();
        context
    }

    fn text(&mut self, context: u32, opcode: u16, text: &str) {
        self.client.send(context, opcode, &string_words(text));
    }
}

#[test]
fn a_context_is_committed_with_its_metadata_and_its_creator() {
    let mut sandboxed = Sandboxed::new();
    let context = sandboxed.context();
    sandboxed.text(context, SET_SANDBOX_ENGINE, "flatpak");
    sandboxed.text(context, SET_APP_ID, "org.example.App");
    sandboxed.text(context, SET_INSTANCE_ID, "instance-1");
    assert!(sandboxed.client.security_contexts().is_empty());

    sandboxed.client.send(context, COMMIT, &[]);
    sandboxed.client.messages();
    let contexts = sandboxed.client.security_contexts();
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts[0].sandbox_engine.as_deref(), Some("flatpak"));
    assert_eq!(contexts[0].app_id.as_deref(), Some("org.example.App"));
    assert_eq!(contexts[0].instance_id.as_deref(), Some("instance-1"));
    assert_eq!(
        contexts[0].creator_client_id,
        sandboxed.client.server_client().id()
    );
    assert!(sandboxed.client.protocol_error().is_none());
}

#[test]
fn the_metadata_is_optional() {
    let mut sandboxed = Sandboxed::new();
    let context = sandboxed.context();
    sandboxed.client.send(context, COMMIT, &[]);
    sandboxed.client.messages();
    let contexts = sandboxed.client.security_contexts();
    assert_eq!(contexts.len(), 1);
    assert!(contexts[0].sandbox_engine.is_none());
    assert!(contexts[0].app_id.is_none());
    assert!(contexts[0].instance_id.is_none());
}

#[test]
fn each_piece_of_metadata_can_be_set_once() {
    for opcode in [SET_SANDBOX_ENGINE, SET_APP_ID, SET_INSTANCE_ID] {
        let mut sandboxed = Sandboxed::new();
        let context = sandboxed.context();
        sandboxed.text(context, opcode, "first");
        sandboxed.client.messages();
        assert!(sandboxed.client.protocol_error().is_none());
        sandboxed.text(context, opcode, "second");
        assert_eq!(
            sandboxed.client.protocol_error(),
            Some((context, ALREADY_SET)),
            "{opcode}"
        );
    }
}

#[test]
fn a_context_that_was_committed_takes_no_more_requests() {
    for opcode in [SET_SANDBOX_ENGINE, SET_APP_ID, SET_INSTANCE_ID, COMMIT] {
        let mut sandboxed = Sandboxed::new();
        let context = sandboxed.context();
        sandboxed.client.send(context, COMMIT, &[]);
        sandboxed.client.messages();
        if opcode == COMMIT {
            sandboxed.client.send(context, COMMIT, &[]);
        } else {
            sandboxed.text(context, opcode, "late");
        }
        assert_eq!(
            sandboxed.client.protocol_error(),
            Some((context, ALREADY_USED)),
            "{opcode}"
        );
        assert_eq!(sandboxed.client.security_contexts().len(), 1);
    }
}

#[test]
fn destroying_a_context_before_the_commit_makes_nothing() {
    let mut sandboxed = Sandboxed::new();
    let context = sandboxed.context();
    sandboxed.client.send(context, CONTEXT_DESTROY, &[]);
    sandboxed.client.messages();
    assert!(sandboxed.client.security_contexts().is_empty());
    assert!(sandboxed.client.protocol_error().is_none());
}

#[test]
fn a_destroyed_context_still_lets_the_commit_that_came_first_count() {
    let mut sandboxed = Sandboxed::new();
    let context = sandboxed.context();
    sandboxed.client.send(context, COMMIT, &[]);
    sandboxed.client.send(context, CONTEXT_DESTROY, &[]);
    sandboxed.client.messages();
    assert_eq!(sandboxed.client.security_contexts().len(), 1);
    assert!(sandboxed.client.protocol_error().is_none());
}

#[test]
fn a_listen_fd_that_is_not_a_listening_unix_socket_is_an_error_of_the_manager() {
    let mut sandboxed = Sandboxed::new();
    let (one, _other) = UnixStream::pair().unwrap();
    sandboxed.client.make_with_fds(
        sandboxed.manager,
        CREATE_LISTENER,
        &[],
        &[],
        &[OwnedFd::from(one), closing()],
    );
    assert_eq!(
        sandboxed.client.protocol_error(),
        Some((sandboxed.manager, INVALID_LISTEN_FD))
    );
}

#[test]
fn a_context_outlives_its_manager() {
    let mut sandboxed = Sandboxed::new();
    let context = sandboxed.context();
    sandboxed.client.send(sandboxed.manager, MANAGER_DESTROY, &[]);
    sandboxed.client.send(context, COMMIT, &[]);
    sandboxed.client.messages();
    assert_eq!(sandboxed.client.security_contexts().len(), 1);
    assert!(sandboxed.client.protocol_error().is_none());
}
