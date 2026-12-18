// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The minimum and maximum size a toplevel asks for

use super::*;
use crate::wayland::{compositor::with_states, shell::xdg::SurfaceCachedState};
use wayland_server::protocol::wl_surface::WlSurface;

const SET_MAX_SIZE: u16 = 7;
const SET_MIN_SIZE: u16 = 8;
const INVALID_SIZE: u32 = 2;

#[test]
fn a_negative_size_is_a_protocol_error() {
    for opcode in [SET_MAX_SIZE, SET_MIN_SIZE] {
        for (width, height) in [(-1, 10), (10, -1)] {
            let mut shell = Shell::new();
            let window = shell.toplevel();
            shell.client.messages();

            shell
                .client
                .send(window.toplevel, opcode, &[width as u32, height as u32]);

            assert_eq!(
                shell.client.protocol_error(),
                Some((window.toplevel, INVALID_SIZE)),
                "{opcode} {width}x{height}"
            );
        }
    }
}

#[test]
fn the_sizes_are_kept_and_zero_is_allowed() {
    let mut shell = Shell::new();
    let window = shell.toplevel();

    shell.client.send(window.toplevel, SET_MAX_SIZE, &[300, 400]);
    shell.client.send(window.toplevel, SET_MIN_SIZE, &[0, 50]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    let surface = shell.client.resource::<WlSurface>(window.surface);
    let (max, min) = with_states(&surface, |states| {
        let mut guard = states.cached_state.get::<SurfaceCachedState>();
        (guard.pending().max_size, guard.pending().min_size)
    });
    assert_eq!(max, (300, 400).into());
    assert_eq!(min, (0, 50).into());
}

#[test]
fn a_size_of_zero_is_allowed_for_both_sides() {
    let mut shell = Shell::new();
    let window = shell.toplevel();

    shell.client.send(window.toplevel, SET_MAX_SIZE, &[0, 0]);
    shell.client.send(window.toplevel, SET_MIN_SIZE, &[0, 0]);
    shell.client.send(window.toplevel, SET_MAX_SIZE, &[5, 0]);
    shell.client.send(window.toplevel, SET_MIN_SIZE, &[0, 5]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
}
