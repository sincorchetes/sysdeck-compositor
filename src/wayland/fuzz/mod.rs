// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A fuzzer of the protocols a client talks to the compositor
//!
//! A client that is not honest sends any request of any object it has, with arguments made up from the
//! signature of the request and drawn from the values that break code, in any order. The compositor may
//! answer with a protocol error, and the client starts over with a new connection, but it must never
//! panic or hang: a client must not be able to take the compositor down.
//!
//! A run is fully determined by its seed. When one fails, the seed is in the message and
//! `FUZZ_SEED=<seed> cargo test fuzz_replay` runs it again.

mod args;
mod capture;
pub(crate) mod client;
pub(crate) mod constraints;
mod gestures;
pub(crate) mod grab_log;
pub(crate) use capture::{CaptureResult, Destroyed, SeenFrame, SourceMade};
mod input;
mod intents;
mod keyboard_api;
mod layers_api;
mod more;
mod more_api;
mod output_api;
mod pick;
mod pointer_api;
mod reads;
mod rng;
mod scripted;
mod seat_api;
mod seat_input;
pub(crate) mod selection;
mod session_lock;
#[cfg(test)]
pub(crate) use more::IdleCall;
pub(crate) use more_api::ActivationCall;
mod small_api;
mod tablet;
pub(crate) use session_lock::{LOCK_SURFACE_SIZE, LockCall};
#[cfg(test)]
pub(crate) use tablet::Over;
pub(crate) use text_input::TextCall;
pub(crate) use xdg::XdgCall;
mod selection_client;
mod shells;
mod state;
#[cfg(test)]
pub(crate) use state::FuzzState;
mod surfaces;
mod syncobj;
#[cfg(test)]
mod tests;
mod text_input;
mod tools;
mod virtual_keyboard;
#[cfg(test)]
pub(crate) use tools::{PopupCall, PopupSeen, parent_geometry};
#[cfg(test)]
pub(crate) use virtual_keyboard::KeyboardSeen;
mod xdg;
mod xdg_api;
