// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a compositor does with the buffer of a surface when the client commits it: reads its pixels

use std::sync::atomic::{AtomicUsize, Ordering};

use wayland_server::protocol::wl_surface::WlSurface;

use crate::wayland::{
    compositor::{self, BufferAssignment, SurfaceAttributes},
    shm::with_buffer_contents,
};

/// How many shm buffers were read, to tell that the runs get as far as the pixels
pub(super) static BUFFERS_READ: AtomicUsize = AtomicUsize::new(0);

/// Reads the memory of the shm buffer the surface just committed, a byte in each page, as the renderer
/// does to upload it
///
/// The file behind the pool belongs to the client, who can make it shorter than the pool says: the read
/// then has to end in an error, never in a fault of the compositor.
pub(super) fn read_committed_buffer(surface: &WlSurface) {
    compositor::with_states(surface, |states| {
        let mut attributes = states.cached_state.get::<SurfaceAttributes>();
        if let Some(BufferAssignment::NewBuffer(buffer)) = attributes.current().buffer.take() {
            // an error is the answer to a buffer that is not shm or whose file is gone
            let _ = with_buffer_contents(&buffer, |pointer, length, _| {
                BUFFERS_READ.fetch_add(1, Ordering::Relaxed);
                let mut sum = 0u8;
                for at in (0..length).step_by(4096) {
                    // SAFETY: `with_buffer_contents` gives a pointer valid for `length` bytes while the
                    // closure runs, and a fault on a page the file no longer has is caught by its guard.
                    sum = sum.wrapping_add(unsafe { pointer.add(at).read_volatile() });
                }
                std::hint::black_box(sum)
            });
        }
    });
}
