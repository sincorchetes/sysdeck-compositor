// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

// TODO calloop source
// - poll POLLHUP/POLLIN on close_fd
// - poll for accept

use calloop::{
    EventSource, Interest, Mode, Poll, PostAction, Readiness, Token, TokenFactory, generic::Generic,
};
use rustix::fs::{FileType, fstat};
use std::{
    io,
    os::unix::{
        io::OwnedFd,
        net::{UnixListener, UnixStream},
    },
};

use crate::wayland::accept_backoff::BackingOffListener;

/// Security context listener event source.
///
/// This implements [`EventSource`] and may be inserted into an event loop.
#[derive(Debug)]
pub struct SecurityContextListenerSource {
    listen_fd: BackingOffListener<UnixListener>,
    close_fd: Generic<OwnedFd>,
}

impl SecurityContextListenerSource {
    pub(super) fn new(listen_fd: UnixListener, close_fd: OwnedFd) -> io::Result<Self> {
        if !matches!(
            FileType::from_raw_mode(fstat(&close_fd)?.st_mode),
            FileType::Fifo | FileType::Socket
        ) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "close_fd is neither a pipe nor a socket",
            ));
        }
        listen_fd.set_nonblocking(true)?;
        let listen_fd = BackingOffListener::new(listen_fd, "security context");
        // close_fd.set_nonblocking(true);
        // XXX POLLHUP
        let close_fd = Generic::new(close_fd, Interest::READ, Mode::Level);
        Ok(Self { listen_fd, close_fd })
    }
}

impl EventSource for SecurityContextListenerSource {
    type Event = UnixStream;
    type Metadata = ();
    type Ret = ();
    type Error = io::Error;

    fn process_events<F: FnMut(Self::Event, &mut ())>(
        &mut self,
        readiness: Readiness,
        token: Token,
        mut callback: F,
    ) -> io::Result<PostAction> {
        // A sandbox's listening socket failing to accept (out of descriptors, ...) must not take the event
        // loop of the whole compositor with it: the error pauses the socket
        let listening = self.listen_fd.process_events(readiness, token, |socket| {
            loop {
                match socket.accept() {
                    Ok((stream, _)) => callback(stream, &mut ()),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                    Err(e) if crate::wayland::socket::accept_error_is_transient(&e) => continue,
                    Err(e) => return Err(e),
                }
            }
        })?;

        let closing = self
            .close_fd
            .process_events(readiness, token, |_, _fd| Ok(PostAction::Remove))?;
        // The token is of one of the two, so the other one answers `Continue`
        Ok(match closing {
            PostAction::Continue => listening,
            closing => closing,
        })
    }

    fn register(&mut self, poll: &mut Poll, token_factory: &mut TokenFactory) -> calloop::Result<()> {
        self.listen_fd.register(poll, token_factory)?;
        self.close_fd.register(poll, token_factory)
    }

    fn reregister(&mut self, poll: &mut Poll, token_factory: &mut TokenFactory) -> calloop::Result<()> {
        self.listen_fd.reregister(poll, token_factory)?;
        self.close_fd.reregister(poll, token_factory)
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.close_fd.unregister(poll)?;
        self.listen_fd.unregister(poll)
    }
}

#[cfg(test)]
mod tests {
    use super::SecurityContextListenerSource;
    use crate::wayland::accept_backoff::test_support;
    use calloop::EventLoop;
    use std::{
        os::unix::net::{UnixListener, UnixStream},
        path::PathBuf,
        time::Duration,
    };

    /// A listening socket in a path of its own, which is removed with the guard
    struct Listening(PathBuf);

    impl Listening {
        fn new(name: &str) -> (Self, UnixListener) {
            let path = std::env::temp_dir().join(format!("sysdeck-listener-{name}-{}", std::process::id()));
            let _ = std::fs::remove_file(&path);
            let listener = UnixListener::bind(&path).unwrap();
            (Self(path), listener)
        }
    }

    impl Drop for Listening {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn dispatch(event_loop: &mut EventLoop<'_, Vec<UnixStream>>, accepted: &mut Vec<UnixStream>) {
        event_loop
            .dispatch(Some(Duration::from_millis(50)), accepted)
            .unwrap();
    }

    #[test]
    fn a_connection_is_accepted_and_the_source_stays() {
        let (path, listener) = Listening::new("accept");
        let (close_fd, _keeps_open) = UnixStream::pair().unwrap();
        let mut event_loop = EventLoop::<Vec<UnixStream>>::try_new().unwrap();
        let source = SecurityContextListenerSource::new(listener, close_fd.into()).unwrap();
        event_loop
            .handle()
            .insert_source(source, |stream, _, accepted| accepted.push(stream))
            .unwrap();

        let mut accepted = Vec::new();
        let _first = UnixStream::connect(&path.0).unwrap();
        dispatch(&mut event_loop, &mut accepted);
        let _second = UnixStream::connect(&path.0).unwrap();
        dispatch(&mut event_loop, &mut accepted);

        assert_eq!(accepted.len(), 2);
    }

    #[test]
    fn when_the_other_end_of_close_fd_goes_the_listener_is_closed() {
        let (path, listener) = Listening::new("hangup");
        let (close_fd, other_end) = UnixStream::pair().unwrap();
        let mut event_loop = EventLoop::<Vec<UnixStream>>::try_new().unwrap();
        let source = SecurityContextListenerSource::new(listener, close_fd.into()).unwrap();
        event_loop
            .handle()
            .insert_source(source, |stream, _, accepted| accepted.push(stream))
            .unwrap();
        assert!(UnixStream::connect(&path.0).is_ok());

        drop(other_end);
        let mut accepted = Vec::new();
        dispatch(&mut event_loop, &mut accepted);
        dispatch(&mut event_loop, &mut accepted);

        // The source was removed, so the listening socket was closed with it.
        assert!(UnixStream::connect(&path.0).is_err());
    }

    #[test]
    fn running_out_of_descriptors_pauses_the_listener_instead_of_spinning() {
        test_support::run_in_child(
            "wayland::security_context::listener_source::tests::child_with_its_descriptors_used_up",
        );
    }

    #[test]
    #[ignore = "run in a child process by running_out_of_descriptors_pauses_the_listener_instead_of_spinning"]
    fn child_with_its_descriptors_used_up() {
        if !test_support::is_child() {
            return;
        }
        let (path, listener) = Listening::new("emfile");
        let (close_fd, _keeps_open) = UnixStream::pair().unwrap();
        let mut event_loop = EventLoop::<Vec<UnixStream>>::try_new().unwrap();
        let source = SecurityContextListenerSource::new(listener, close_fd.into()).unwrap();
        event_loop
            .handle()
            .insert_source(source, |stream, _, accepted| accepted.push(stream))
            .unwrap();
        let _client = UnixStream::connect(&path.0).unwrap();
        let descriptors = test_support::use_up_descriptors();

        test_support::assert_pauses_then_accepts(&mut event_loop, descriptors);
    }
}
