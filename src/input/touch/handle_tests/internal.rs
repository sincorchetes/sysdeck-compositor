// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The state the touch points keep apart from the handle

use super::*;
use crate::input::touch::{TouchInternal, frame_marker};

#[test]
fn a_frame_that_is_pending_keeps_one_marker_and_gives_it_back_with_the_state() {
    let mut internal = TouchInternal::<FuzzState>::new(|| unreachable!("no touch point is down"));

    let first = internal.frame_marker();
    let again = internal.frame_marker();
    assert_eq!(first.0, again.0, "a frame has one marker");
    let id = first.0;
    drop(internal);

    assert!(
        !frame_marker::remove(id),
        "the marker was freed when the state was dropped"
    );
}

#[test]
fn a_state_without_a_pending_frame_has_nothing_to_give_back() {
    let internal = TouchInternal::<FuzzState>::new(|| unreachable!("no touch point is down"));

    drop(internal);
}
