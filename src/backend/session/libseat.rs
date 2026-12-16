// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//!
//! Implementation of the [`Session`] trait through the libseat.
//!
//! This requires libseat to be available on the system.

use libseat::{Seat, SeatEvent};
use std::{
    cell::RefCell,
    collections::HashMap,
    os::unix::io::{AsFd, AsRawFd, FromRawFd, OwnedFd, RawFd},
    path::Path,
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use rustix::{fs::OFlags, io::Errno};

use calloop::{
    EventSource, Poll, PostAction, Readiness, Token, TokenFactory,
    channel::{self, Channel},
};

use crate::backend::session::{AsErrno, Event as SessionEvent, Session};

use tracing::{debug, info_span, instrument, warn};

use super::seat_event::handle_seat_event;

#[derive(Debug)]
struct LibSeatSessionImpl {
    seat: RefCell<Seat>,
    active: Arc<AtomicBool>,
    devices: RefCell<HashMap<RawFd, libseat::Device>>,
}

impl Drop for LibSeatSessionImpl {
    fn drop(&mut self) {
        debug!("Closing seat")
    }
}

/// [`Session`] via the libseat
#[derive(Debug, Clone)]
pub struct LibSeatSession {
    internal: Weak<LibSeatSessionImpl>,
    seat_name: String,
    span: tracing::Span,
}

/// `SessionNotifier` via the libseat
#[derive(Debug)]
pub struct LibSeatSessionNotifier {
    internal: Rc<LibSeatSessionImpl>,
    rx: Channel<SeatEvent>,
    token: Option<Token>,
    span: tracing::Span,
}

impl LibSeatSession {
    /// Tries to create a new session via libseat.
    pub fn new() -> Result<(LibSeatSession, LibSeatSessionNotifier), Error> {
        let span = info_span!("backend_session", "type" = "libseat");
        let _guard = span.enter();
        let (tx, rx) = calloop::channel::channel();

        let seat = {
            // This runs inside a C callback, where a panic aborts the process: a send that
            // fails (the receiver is gone) is only logged.
            Seat::open(move |_seat, event| {
                match event {
                    SeatEvent::Enable => debug!("Enable callback called"),
                    SeatEvent::Disable => debug!("Disable callback called"),
                }
                if tx.send(event).is_err() {
                    warn!("The session event channel is closed, the event is lost");
                }
            })
        };

        drop(_guard);
        let mut seat =
            seat.map_err(|err| Error::FailedToOpenSession(Errno::from_raw_os_error(err.into())))?;
        let seat_name = seat.name().to_owned();

        // In some cases enable_seat event is available right after startup
        // so, we can dispatch it
        seat.dispatch(0).map_err(|_| Error::SessionLost)?;
        let active = matches!(rx.try_recv(), Ok(SeatEvent::Enable));

        let internal = Rc::new(LibSeatSessionImpl {
            seat: RefCell::new(seat),
            active: Arc::new(AtomicBool::new(active)),
            devices: RefCell::new(HashMap::new()),
        });

        let session = LibSeatSession {
            internal: Rc::downgrade(&internal),
            seat_name,
            span: span.clone(),
        };

        let notifier = LibSeatSessionNotifier {
            internal,
            rx,
            token: None,
            span,
        };

        Ok((session, notifier))
    }
}

impl Session for LibSeatSession {
    type Error = Error;

    #[instrument(parent = &self.span, skip(self))]
    fn open(&mut self, path: &Path, _flags: OFlags) -> Result<OwnedFd, Self::Error> {
        if let Some(session) = self.internal.upgrade() {
            debug!("Opening device: {:?}", path);

            let opened = session.seat.borrow_mut().open_device(&path);
            let device =
                opened.map_err(|err| Error::FailedToOpenDevice(Errno::from_raw_os_error(err.into())))?;
            let raw_fd = device.as_fd().as_raw_fd();

            // An fd number the kernel hands out again while its entry is still here belonged to a
            // device that was dropped without `close`: give that one back to the seat now, or its
            // id would never be released.
            let stale = session.devices.borrow_mut().insert(raw_fd, device);
            if let Some(stale) = stale {
                if let Err(err) = session.seat.borrow_mut().close_device(stale) {
                    warn!("Failed to release a device that was dropped without close: {err:?}");
                }
            }

            // SAFETY: `libseat::Device` does not close fd on drop
            Ok(unsafe { OwnedFd::from_raw_fd(raw_fd) })
        } else {
            Err(Error::SessionLost)
        }
    }

    #[instrument(parent = &self.span, skip(self))]
    fn close(&mut self, fd: OwnedFd) -> Result<(), Self::Error> {
        if let Some(session) = self.internal.upgrade() {
            debug!("Closing device: {:?}", fd);

            if let Some(dev) = session.devices.borrow_mut().remove(&fd.as_fd().as_raw_fd()) {
                session
                    .seat
                    .borrow_mut()
                    .close_device(dev)
                    .map_err(|err| Error::FailedToCloseDevice(Errno::from_raw_os_error(err.into())))
            } else {
                Ok(())
            }
            // `fd` is closed on drop
        } else {
            Err(Error::SessionLost)
        }
    }

    #[instrument(parent = &self.span, skip(self))]
    fn change_vt(&mut self, vt: i32) -> Result<(), Self::Error> {
        if let Some(session) = self.internal.upgrade() {
            debug!("Session switch: {:?}", vt);
            session
                .seat
                .borrow_mut()
                .switch_session(vt)
                .map_err(|err| Error::FailedToChangeVt(Errno::from_raw_os_error(err.into())))
        } else {
            Err(Error::SessionLost)
        }
    }

    fn is_active(&self) -> bool {
        if let Some(internal) = self.internal.upgrade() {
            internal.active.load(Ordering::SeqCst)
        } else {
            false
        }
    }

    fn seat(&self) -> String {
        self.seat_name.clone()
    }
}

impl LibSeatSessionNotifier {
    /// Creates a new session object belonging to this notifier.
    pub fn session(&self) -> LibSeatSession {
        LibSeatSession {
            internal: Rc::downgrade(&self.internal),
            seat_name: self.internal.seat.borrow_mut().name().to_owned(),
            span: self.span.clone(),
        }
    }
}

impl EventSource for LibSeatSessionNotifier {
    type Event = SessionEvent;
    type Metadata = ();
    type Ret = ();
    type Error = Error;

    #[profiling::function]
    fn process_events<F>(
        &mut self,
        readiness: Readiness,
        token: Token,
        mut callback: F,
    ) -> Result<PostAction, Error>
    where
        F: FnMut(SessionEvent, &mut ()),
    {
        if Some(token) == self.token {
            // The connection to seatd or logind is gone: the session is lost, not a crash.
            self.internal
                .seat
                .borrow_mut()
                .dispatch(0)
                .map_err(|_| Error::SessionLost)?;
        }

        let internal = &self.internal;
        let mut lost = false;
        let result = self.rx.process_events(readiness, token, |event, _| match event {
            channel::Event::Msg(event) => {
                let handled = handle_seat_event(
                    event,
                    &internal.active,
                    |event| callback(event, &mut ()),
                    || {
                        internal
                            .seat
                            .borrow_mut()
                            .disable()
                            .map_err(|_| Error::SessionLost)
                    },
                );
                lost |= handled.is_err();
            }
            channel::Event::Closed => {
                // Tx is stored inside of Seat, and Rc<Seat> is stored in LibSeatSessionNotifier so this is unreachable
            }
        });
        if lost {
            return Err(Error::SessionLost);
        }
        result.map_err(|_| Error::SessionLost)
    }

    fn register(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        self.rx.register(poll, factory)?;

        self.token = Some(factory.token());
        let mut seat = self.internal.seat.borrow_mut();
        // Safety: the seat fd cannot be close without removing the LibSeatSessionNotifier from the event loop
        unsafe {
            poll.register(
                seat.get_fd().unwrap(),
                calloop::Interest::READ,
                calloop::Mode::Level,
                self.token.unwrap(),
            )
        }
    }

    fn reregister(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        self.rx.reregister(poll, factory)?;

        self.token = Some(factory.token());
        let mut seat = self.internal.seat.borrow_mut();
        poll.reregister(
            seat.get_fd().unwrap(),
            calloop::Interest::READ,
            calloop::Mode::Level,
            self.token.unwrap(),
        )
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.rx.unregister(poll)?;

        self.token = None;
        let mut seat = self.internal.seat.borrow_mut();
        poll.unregister(seat.get_fd().unwrap())
    }
}

/// Errors related to direct/tty sessions
#[derive(thiserror::Error, Debug)]
pub enum Error {
    /// Failed to open session
    #[error("Failed to open session: {0}")]
    FailedToOpenSession(Errno),

    /// Failed to open device
    #[error("Failed to open device: {0}")]
    FailedToOpenDevice(Errno),

    /// Failed to close device
    #[error("Failed to close device: {0}")]
    FailedToCloseDevice(Errno),

    /// Failed to close device
    #[error("Failed to change vt: {0}")]
    FailedToChangeVt(Errno),

    /// Session is already closed,
    #[error("Session is already closed")]
    SessionLost,
}

impl AsErrno for Error {
    fn as_errno(&self) -> Option<i32> {
        match self {
            &Self::FailedToOpenSession(errno)
            | &Self::FailedToOpenDevice(errno)
            | &Self::FailedToCloseDevice(errno)
            | &Self::FailedToChangeVt(errno) => Some(errno.raw_os_error()),
            _ => None,
        }
    }
}
