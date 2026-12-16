// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Compile-time facts about the thread-safety and the size of the public types
//! that `sysdeck-wm` moves across threads or stores.
//!
//! A change that breaks one of these facts fails to compile, so it is a decision, not an accident.

mod geometry;
mod runtime;
