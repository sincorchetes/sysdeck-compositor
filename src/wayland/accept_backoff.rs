// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A listening socket that pauses after `accept` fails
//!
//! The listening sockets are polled level-triggered. When `accept` fails for a reason that does not go away
//! by itself (out of descriptors, out of memory...), the pending connection stays in the backlog and the
//! socket is ready again at once: trying again on every pass of the loop would spin. Instead the socket stops
//! being polled for [`RETRY_AFTER`], and is polled again when a timer fires.

use std::{
    io,
    os::unix::io::AsFd,
    time::{Duration, Instant},
};

use calloop::{
    EventSource, Interest, Mode, Poll, PostAction, Readiness, Token, TokenFactory,
    generic::Generic,
    timer::{TimeoutAction, Timer},
};
use tracing::warn;

/// How long a listening socket is left alone after `accept` failed
pub(crate) const RETRY_AFTER: Duration = Duration::from_millis(100);

/// The shortest time between two warnings about the same socket
const WARNING_INTERVAL: Duration = Duration::from_secs(10);

/// A listening socket, polled for new connections unless `accept` failed a moment ago
#[derive(Debug)]
pub(crate) struct BackingOffListener<T: AsFd> {
    socket: Generic<T>,
    retry: Option<Timer>,
    last_warning: Option<Instant>,
    description: &'static str,
}

impl<T: AsFd> BackingOffListener<T> {
    /// Wraps a listening socket; `description` names it in the warnings
    pub(crate) fn new(socket: T, description: &'static str) -> Self {
        Self {
            socket: Generic::new(socket, Interest::READ, Mode::Level),
            retry: None,
            last_warning: None,
            description,
        }
    }

    pub(crate) fn get_ref(&self) -> &T {
        self.socket.get_ref()
    }

    /// Calls `accept_all` when the socket is ready, and pauses the socket when it fails
    ///
    /// `accept_all` takes the pending connections and returns the first error that is not worth retrying
    /// at once.
    pub(crate) fn process_events(
        &mut self,
        readiness: Readiness,
        token: Token,
        mut accept_all: impl FnMut(&T) -> io::Result<()>,
    ) -> io::Result<PostAction> {
        if self.retry_is_due(readiness, token)? {
            self.resume();
            return Ok(PostAction::Reregister);
        }
        if self.retry.is_some() {
            return Ok(PostAction::Continue);
        }

        let mut failure = None;
        self.socket.process_events(readiness, token, |_, socket| {
            failure = accept_all(socket).err();
            Ok(PostAction::Continue)
        })?;
        Ok(match failure {
            Some(err) => {
                self.back_off(&err, Instant::now());
                PostAction::Reregister
            }
            None => PostAction::Continue,
        })
    }

    pub(crate) fn register(
        &mut self,
        poll: &mut Poll,
        token_factory: &mut TokenFactory,
    ) -> calloop::Result<()> {
        self.socket.register(poll, token_factory)?;
        match &mut self.retry {
            Some(timer) => timer.register(poll, token_factory),
            None => Ok(()),
        }
    }

    pub(crate) fn reregister(
        &mut self,
        poll: &mut Poll,
        token_factory: &mut TokenFactory,
    ) -> calloop::Result<()> {
        self.socket.reregister(poll, token_factory)?;
        match &mut self.retry {
            Some(timer) => timer.reregister(poll, token_factory),
            None => Ok(()),
        }
    }

    pub(crate) fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.socket.unregister(poll)?;
        match &mut self.retry {
            Some(timer) => timer.unregister(poll),
            None => Ok(()),
        }
    }

    fn retry_is_due(&mut self, readiness: Readiness, token: Token) -> io::Result<bool> {
        let Some(timer) = &mut self.retry else {
            return Ok(false);
        };
        let mut due = false;
        timer.process_events(readiness, token, |_, _| {
            due = true;
            TimeoutAction::Drop
        })?;
        Ok(due)
    }

    fn back_off(&mut self, err: &io::Error, now: Instant) {
        if self.warning_is_due(now) {
            warn!(
                ?err,
                socket = self.description,
                "Failed to accept a client, will try again"
            );
        }
        self.socket.interest = Interest::EMPTY;
        self.retry = Some(Timer::from_duration(RETRY_AFTER));
    }

    fn resume(&mut self) {
        self.socket.interest = Interest::READ;
        self.retry = None;
    }

    fn warning_is_due(&mut self, now: Instant) -> bool {
        let due = self
            .last_warning
            .is_none_or(|last| now.saturating_duration_since(last) >= WARNING_INTERVAL);
        if due {
            self.last_warning = Some(now);
        }
        due
    }
}

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
mod tests;
