// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand, to change the output of the compositor and ask what it knows of it

use super::client::FuzzClient;
use crate::output::Output;

impl FuzzClient {
    /// The output the compositor offers
    #[cfg(test)]
    pub(crate) fn output(&self) -> Output {
        self.state.input.output.clone()
    }
}

impl FuzzClient {
    /// The compositor's handle of the client
    #[cfg(test)]
    pub(crate) fn client_handle(&self) -> wayland_server::Client {
        self.client.clone()
    }
}
