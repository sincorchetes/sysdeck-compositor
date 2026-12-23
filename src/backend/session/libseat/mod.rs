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

mod error;
mod notifier;
mod session_impl;
mod session_trait;
#[cfg(test)]
mod tests;

pub use error::*;
pub use session_impl::*;
