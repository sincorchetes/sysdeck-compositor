// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{
    io,
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::{Duration, Instant},
};

use calloop::{EventLoop, EventSource, Poll, PostAction, Readiness, Token, TokenFactory};

use super::{BackingOffListener, RETRY_AFTER, WARNING_INTERVAL, test_support::out_of_descriptors};

/// What the source reports: `None` for an `accept` that failed, the stream of an accepted client
type Seen = Vec<Option<UnixStream>>;

/// A listening socket whose first `failures` calls to `accept` fail as if the descriptors had run out
struct FailingAtFirst {
    listener: BackingOffListener<UnixListener>,
    failures: u32,
}

impl EventSource for FailingAtFirst {
    type Event = Option<UnixStream>;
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
        F: FnMut(Self::Event, &mut ()),
    {
        let failures = &mut self.failures;
        self.listener.process_events(readiness, token, |socket| {
            if *failures > 0 {
                *failures -= 1;
                callback(None, &mut ());
                return Err(out_of_descriptors());
            }
            loop {
                match socket.accept() {
                    Ok((stream, _)) => callback(Some(stream), &mut ()),
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                    Err(err) => return Err(err),
                }
            }
        })
    }

    fn register(&mut self, poll: &mut Poll, token_factory: &mut TokenFactory) -> calloop::Result<()> {
        self.listener.register(poll, token_factory)
    }

    fn reregister(&mut self, poll: &mut Poll, token_factory: &mut TokenFactory) -> calloop::Result<()> {
        self.listener.reregister(poll, token_factory)
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.listener.unregister(poll)
    }
}

/// A listening socket in a path of its own, which is removed with the guard
struct Listening(PathBuf);

impl Listening {
    fn new(name: &str) -> (Self, UnixListener) {
        let path = std::env::temp_dir().join(format!("sysdeck-backoff-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        (Self(path), listener)
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn event_loop_failing_at_first(listener: UnixListener, failures: u32) -> EventLoop<'static, Seen> {
    let event_loop = EventLoop::<Seen>::try_new().unwrap();
    let source = FailingAtFirst {
        listener: BackingOffListener::new(listener, "test"),
        failures,
    };
    event_loop
        .handle()
        .insert_source(source, |event, _, seen| seen.push(event))
        .unwrap();
    event_loop
}

fn dispatch_for(event_loop: &mut EventLoop<'_, Seen>, seen: &mut Seen, time: Duration) {
    let end = Instant::now() + time;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        event_loop.dispatch(Some(left), seen).unwrap();
    }
}

fn failed_attempts(seen: &Seen) -> usize {
    seen.iter().filter(|event| event.is_none()).count()
}

#[test]
fn a_failed_accept_is_not_retried_until_the_pause_is_over() {
    let (path, listener) = Listening::new("pause");
    let mut event_loop = event_loop_failing_at_first(listener, u32::MAX);
    let _client = UnixStream::connect(&path.0).unwrap();

    let mut seen = Seen::new();
    for _ in 0..20 {
        event_loop.dispatch(Some(Duration::ZERO), &mut seen).unwrap();
    }
    assert_eq!(
        failed_attempts(&seen),
        1,
        "the socket was polled again during the pause"
    );

    dispatch_for(&mut event_loop, &mut seen, RETRY_AFTER + RETRY_AFTER / 2);
    assert_eq!(
        failed_attempts(&seen),
        2,
        "the socket was not polled again after the pause"
    );
}

#[test]
fn the_pending_client_is_accepted_after_the_pause() {
    let (path, listener) = Listening::new("resume");
    let mut event_loop = event_loop_failing_at_first(listener, 1);
    let _client = UnixStream::connect(&path.0).unwrap();

    let mut seen = Seen::new();
    dispatch_for(&mut event_loop, &mut seen, RETRY_AFTER * 3);

    assert_eq!(failed_attempts(&seen), 1);
    assert_eq!(seen.iter().filter(|event| event.is_some()).count(), 1);
}

#[test]
fn a_paused_socket_can_be_disabled_and_enabled_again() {
    let (path, listener) = Listening::new("disable");
    let mut event_loop = EventLoop::<Seen>::try_new().unwrap();
    let source = FailingAtFirst {
        listener: BackingOffListener::new(listener, "test"),
        failures: 1,
    };
    let token = event_loop
        .handle()
        .insert_source(source, |event, _, seen| seen.push(event))
        .unwrap();
    let _client = UnixStream::connect(&path.0).unwrap();
    let mut seen = Seen::new();
    event_loop.dispatch(Some(Duration::ZERO), &mut seen).unwrap();
    assert_eq!(failed_attempts(&seen), 1);

    // Enabling registers the socket again, which fails if disabling had left it registered
    event_loop.handle().disable(&token).unwrap();
    event_loop.handle().enable(&token).unwrap();
    dispatch_for(&mut event_loop, &mut seen, RETRY_AFTER * 3);

    assert_eq!(seen.iter().filter(|event| event.is_some()).count(), 1);
}

#[test]
fn a_socket_that_keeps_failing_warns_once_in_a_while() {
    let (_path, listener) = Listening::new("warn");
    let mut listener = BackingOffListener::new(listener, "test");
    let start = Instant::now();

    assert!(listener.warning_is_due(start));
    assert!(!listener.warning_is_due(start + RETRY_AFTER));
    assert!(!listener.warning_is_due(start + WARNING_INTERVAL - RETRY_AFTER));
    assert!(listener.warning_is_due(start + WARNING_INTERVAL));
}
