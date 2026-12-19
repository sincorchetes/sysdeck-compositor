// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! When a frame is overdue, and which surfaces count as unmapped

use super::*;
use crate::wayland::compositor::with_states;

const SURFACE_ATTACH: u16 = 1;
const SURFACE_COMMIT: u16 = 6;

#[test]
fn a_surface_that_was_never_sent_a_frame_is_overdue_only_when_there_is_a_throttle() {
    let state = SurfaceFrameThrottlingState::default();

    assert!(state.is_overdue(ms(1000), Some(ms(100))));
    assert!(!state.is_overdue(ms(1000), None));
}

#[test]
fn a_frame_is_overdue_once_more_than_the_throttle_has_passed_since_the_last() {
    let state = SurfaceFrameThrottlingState::default();
    state.update_last_sent(ms(1000));

    assert!(!state.is_overdue(ms(1050), Some(ms(100))));
    assert!(
        !state.is_overdue(ms(1100), Some(ms(100))),
        "exactly the throttle is not more"
    );
    assert!(state.is_overdue(ms(1101), Some(ms(100))));
    assert!(
        !state.is_overdue(ms(900), Some(ms(100))),
        "a time before the last is not overdue"
    );
    assert!(!state.is_overdue(ms(5000), None));
}

#[test]
fn a_surface_with_no_state_for_the_renderer_is_not_unmapped_and_one_with_no_buffer_is() {
    let mut windowed = Windowed::new();
    let surface = windowed.surface();
    assert!(!with_states(&surface, |states| surface_is_unmapped(states)));

    windowed.show(16, 16);
    assert!(!with_states(&surface, |states| surface_is_unmapped(states)));

    let (id, client) = (windowed.menus.window.surface, &mut windowed.menus.shell.client);
    client.send(id, SURFACE_ATTACH, &[0, 0, 0]);
    client.send(id, SURFACE_COMMIT, &[]);
    client.messages();
    assert!(with_states(&surface, |states| surface_is_unmapped(states)));
}
