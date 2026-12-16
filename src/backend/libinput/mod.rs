// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Implementation of input backend trait for types provided by `libinput`

use crate::backend::input::{
    self as backend, Axis, AxisRelativeDirection, AxisSource, InputBackend, InputEvent, InputTime,
};
#[cfg(feature = "backend_session")]
use crate::backend::session::{AsErrno, Session};
use input as libinput;
use input::{AsRaw, event};

use std::{
    io,
    os::unix::io::{AsFd, BorrowedFd},
    path::PathBuf,
};
#[cfg(feature = "backend_session")]
use std::{os::unix::io::OwnedFd, path::Path};

use calloop::{EventSource, Interest, Mode, Poll, PostAction, Readiness, Token, TokenFactory};

use tracing::{debug_span, info, trace};

mod tablet;

/// Libinput based [`InputBackend`].
///
/// Tracks input of all devices given manually or via a udev seat to a provided libinput
/// context.
#[derive(Debug)]
pub struct LibinputInputBackend {
    context: libinput::Libinput,
    token: Option<Token>,
    span: tracing::Span,
}

impl LibinputInputBackend {
    /// Initialize a new [`LibinputInputBackend`] from a given already initialized
    /// [libinput context](libinput::Libinput).
    pub fn new(context: libinput::Libinput) -> Self {
        let span = debug_span!("backend_libinput");
        let _guard = span.enter();

        info!("Initializing a libinput backend");

        drop(_guard);
        LibinputInputBackend {
            context,
            token: None,
            span,
        }
    }

    /// Returns a reference to the underlying libinput context
    pub fn context(&self) -> &libinput::Libinput {
        &self.context
    }
}

mod device;
mod gesture;
mod input_backend;
mod keyboard_switch;
mod pointer;
mod source;
mod touch;

pub use input_backend::*;
pub use pointer::*;
