// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Things a client does in more than one request, which a walk through single requests seldom does

use super::{args, client::FuzzClient, rng::Rng};

const ATTACH: u16 = 1;
const DAMAGE: u16 = 2;
const COMMIT: u16 = 6;

impl FuzzClient {
    /// Shows a buffer on a surface: attaches it, damages the surface and commits
    ///
    /// The compositor reads the pixels of what is committed, so this is what reaches the memory a client
    /// shares. The buffer and the surface are any that the client has, valid or not for each other.
    pub(super) fn show(&mut self, rng: &mut Rng) {
        let surfaces = self.objects_of("wl_surface");
        let buffers = self.objects_of("wl_buffer");
        if surfaces.is_empty() || buffers.is_empty() {
            return;
        }
        let surface = *rng.pick(&surfaces);
        let buffer = *rng.pick(&buffers);
        self.send(surface, ATTACH, &[buffer, 0, 0]);
        let area = [
            args::number(rng) % 64,
            args::number(rng) % 64,
            args::number(rng) % 64,
            args::number(rng) % 64,
        ];
        self.send(surface, DAMAGE, &area);
        self.send(surface, COMMIT, &[]);
    }
}
