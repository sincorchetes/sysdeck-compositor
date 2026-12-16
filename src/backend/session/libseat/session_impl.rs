// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The libseat session and its notifier types.

use super::*;

#[derive(Debug)]
pub(super) struct LibSeatSessionImpl {
    pub(super) seat: RefCell<Seat>,
    pub(super) active: Arc<AtomicBool>,
    pub(super) devices: RefCell<HashMap<RawFd, libseat::Device>>,
}

impl Drop for LibSeatSessionImpl {
    fn drop(&mut self) {
        debug!("Closing seat")
    }
}

/// [`Session`] via the libseat
#[derive(Debug, Clone)]
pub struct LibSeatSession {
    pub(super) internal: Weak<LibSeatSessionImpl>,
    pub(super) seat_name: String,
    pub(super) span: tracing::Span,
}

/// `SessionNotifier` via the libseat
#[derive(Debug)]
pub struct LibSeatSessionNotifier {
    pub(super) internal: Rc<LibSeatSessionImpl>,
    pub(super) rx: Channel<SeatEvent>,
    pub(super) token: Option<Token>,
    pub(super) span: tracing::Span,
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
