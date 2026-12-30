// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Wayland listening socket.
//!
//! This module provides an [`EventSource`] that invokes a callback when a new client has connected to the
//! socket. This is one of the ways a Wayland compositor allows clients to discover the compositor.
//!
//! The callback provides a [`UnixStream`] that represents the client connection. You need to create the
//! client using this stream by calling [`DisplayHandle::insert_client`](wayland_server::DisplayHandle::insert_client).
//!
//! # Example usage
//!
//! ```no_run
//! # use std::sync::Arc;
//! use sysdeck_compositor::wayland::socket::ListeningSocketSource;
//!
//! // data passed into calloop
//! struct Example {
//!     display: wayland_server::Display<()>,
//! }
//!
//! let event_loop = calloop::EventLoop::<Example>::try_new().unwrap();
//! let mut display = wayland_server::Display::<()>::new().unwrap();
//!
//! // Create a socket for clients to discover the compositor.
//! //
//! // This function will select the next open name for a listening socket.
//! let listening_socket = ListeningSocketSource::new_auto().unwrap();
//!
//! event_loop.handle().insert_source(listening_socket, |client_stream, _, state| {
//!     // Inside the callback, you should insert the client into the display.
//!     //
//!     // You may also associate some data with the client when inserting the client.
//!     state.display.handle().insert_client(client_stream, Arc::new(ExampleClientData));
//! });
//!
//! # struct ExampleClientData;
//! #
//! # impl wayland_server::backend::ClientData for ExampleClientData {
//! #     fn initialized(&self, _: wayland_server::backend::ClientId) {}
//! #     fn disconnected(
//! #         &self,
//! #         _: wayland_server::backend::ClientId,
//! #         _: wayland_server::backend::DisconnectReason
//! #     ) {}
//! # }
//! ```

use std::{ffi::OsStr, io, os::unix::net::UnixStream};

use calloop::{EventSource, Poll, PostAction, Readiness, Token, TokenFactory};
use tracing::{debug, info};
use wayland_server::{BindError, ListeningSocket};

use super::accept_backoff::BackingOffListener;

/// Whether an error of `accept` only concerns the one connection that was being accepted
///
/// A connection that the peer gave up on before it was accepted, or a call that a signal interrupted:
/// the next `accept` is as good as the last one was going to be.
pub(crate) fn accept_error_is_transient(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::ConnectionAborted | io::ErrorKind::Interrupted
    )
}

/// A Wayland listening socket event source.
///
/// This implements [`EventSource`] and may be inserted into an event loop.
#[derive(Debug)]
pub struct ListeningSocketSource {
    socket: BackingOffListener<ListeningSocket>,
}

impl ListeningSocketSource {
    /// Creates a new listening socket, automatically choosing the next available `wayland` socket name.
    pub fn new_auto() -> Result<ListeningSocketSource, BindError> {
        // Try socket numbers 1-32. Remember the upper bound of Range is exclusive.
        //
        // We don't try wayland-0 due since clients may connect to the wrong compositor. Clients these days
        // should be connecting based off the WAYLAND_DISPLAY or WAYLAND_SOCKET environment variables.
        let socket = ListeningSocket::bind_auto("wayland", 1..33)?;

        info!(name = ?socket.socket_name(), "Created new socket");

        Ok(ListeningSocketSource::from_socket(socket))
    }

    /// Creates a new listening socket with the specified name.
    pub fn with_name(name: &str) -> Result<ListeningSocketSource, BindError> {
        let socket = ListeningSocket::bind(name)?;
        info!(name = ?socket.socket_name(), "Created new socket");

        Ok(ListeningSocketSource::from_socket(socket))
    }

    fn from_socket(socket: ListeningSocket) -> ListeningSocketSource {
        ListeningSocketSource {
            socket: BackingOffListener::new(socket, "wayland"),
        }
    }

    /// Returns the name of the listening socket.
    pub fn socket_name(&self) -> &OsStr {
        self.socket.get_ref().socket_name().unwrap()
    }
}

impl EventSource for ListeningSocketSource {
    /// A stream to the new client.
    ///
    /// You must register the  client using the stream by calling
    /// [`DisplayHandle::insert_client`](wayland_server::DisplayHandle::insert_client).
    type Event = UnixStream;
    type Metadata = ();
    type Ret = ();
    type Error = io::Error;

    fn process_events<F>(
        &mut self,
        readiness: Readiness,
        token: Token,
        mut callback: F,
    ) -> io::Result<PostAction>
    where
        F: FnMut(Self::Event, &mut Self::Metadata) -> Self::Ret,
    {
        // Out of descriptors, out of memory...: no client can be taken now, but the compositor must go on
        // serving the ones it has, so the error pauses the socket instead of ending the event loop.
        self.socket.process_events(readiness, token, |socket| {
            loop {
                match socket.accept() {
                    Ok(Some(client)) => {
                        debug!(socket = ?socket.socket_name(), client = ?client, "New client connected");
                        callback(client, &mut ());
                    }
                    Ok(None) => return Ok(()),
                    Err(err) if accept_error_is_transient(&err) => continue,
                    Err(err) => return Err(err),
                }
            }
        })
    }

    fn register(&mut self, poll: &mut Poll, token_factory: &mut TokenFactory) -> calloop::Result<()> {
        self.socket.register(poll, token_factory)
    }

    fn reregister(&mut self, poll: &mut Poll, token_factory: &mut TokenFactory) -> calloop::Result<()> {
        self.socket.reregister(poll, token_factory)
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.socket.unregister(poll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::accept_backoff::test_support;

    #[test]
    fn running_out_of_descriptors_pauses_the_socket_instead_of_spinning() {
        test_support::run_in_child("wayland::socket::tests::child_with_its_descriptors_used_up");
    }

    #[test]
    #[ignore = "run in a child process by running_out_of_descriptors_pauses_the_socket_instead_of_spinning"]
    fn child_with_its_descriptors_used_up() {
        if !test_support::is_child() {
            return;
        }
        let name = format!("sysdeck-emfile-{}", std::process::id());
        let source = ListeningSocketSource::with_name(&name).unwrap();
        let mut event_loop = calloop::EventLoop::<Vec<UnixStream>>::try_new().unwrap();
        event_loop
            .handle()
            .insert_source(source, |client, _, accepted| accepted.push(client))
            .unwrap();
        let _client = UnixStream::connect(std::env::temp_dir().join(&name)).unwrap();
        let descriptors = test_support::use_up_descriptors();

        test_support::assert_pauses_then_accepts(&mut event_loop, descriptors);
    }

    #[test]
    fn a_connection_given_up_on_is_not_a_reason_to_stop() {
        assert!(accept_error_is_transient(&io::Error::from(
            io::ErrorKind::ConnectionAborted
        )));
        assert!(accept_error_is_transient(&io::Error::from(
            io::ErrorKind::Interrupted
        )));
    }

    #[test]
    fn running_out_of_descriptors_is_not_transient_but_must_not_end_the_loop() {
        // EMFILE: the connection stays queued, so retrying at once would spin
        assert!(!accept_error_is_transient(&io::Error::from_raw_os_error(
            rustix::io::Errno::MFILE.raw_os_error()
        )));
    }
}
