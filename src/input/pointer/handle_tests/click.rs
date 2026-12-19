// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The grab a click starts keeps the surface focused and still passes on every other event

use super::*;
use crate::{backend::input::Axis, input::pointer::AxisFrame};

const BTN_LEFT: u32 = 0x110;
const RELATIVE_MOTION: u16 = 0;

/// A pointer over its surface with the left button down, so that the click grab is the one that gets events
fn clicking() -> Pointing {
    let mut pointing = Pointing::new();
    pointing.client.pointer_moves(pointing.surface, 5.0, 5.0);
    pointing.button(BTN_LEFT, true, 1);
    assert!(pointing.with(|pointer, _| pointer.is_grabbed()));
    pointing.client.messages();
    pointing
}

#[test]
fn a_relative_motion_reaches_the_client_during_a_click() {
    let mut pointing = clicking();

    pointing
        .client
        .relative_motion(pointing.surface, (2.0, 3.0), (4.0, 5.0), 1);

    let relative = pointing.relative;
    assert_eq!(opcodes(&pointing.events_of(relative)), [RELATIVE_MOTION]);
}

#[test]
fn a_scroll_reaches_the_client_during_a_click() {
    let mut pointing = clicking();

    pointing
        .client
        .pointer_scrolls(AxisFrame::new(InputTime::from_millis(2)).value(Axis::Vertical, 3.0));

    let opcodes = opcodes(&pointing.events());
    assert!(opcodes.contains(&AXIS), "{opcodes:?}");
    assert_eq!(opcodes.last(), Some(&FRAME));
}

#[test]
fn a_frame_reaches_the_client_during_a_click() {
    let mut pointing = clicking();

    pointing.with(|pointer, data| pointer.frame(data));

    assert_eq!(opcodes(&pointing.events()), [FRAME]);
}

#[test]
fn the_gestures_reach_the_client_during_a_click() {
    let mut pointing = clicking();
    let (swipe, pinch, hold) = (pointing.swipe, pointing.pinch, pointing.hold);

    pointing.client.swipe_begin(2, 3);
    pointing.client.swipe_update(1.0, 2.0);
    pointing.client.swipe_end(3, false);
    pointing.client.pinch_begin(4, 2);
    pointing.client.pinch_update(1.0, 2.0, 1.5, 10.0);
    pointing.client.pinch_end(5, false);
    pointing.client.hold_begin(6, 1);
    pointing.client.hold_end(7, false);

    let messages = pointing.client.messages();
    assert_eq!(opcodes(&events_in(&messages, swipe)), [0, 1, 2]);
    assert_eq!(opcodes(&events_in(&messages, pinch)), [0, 1, 2]);
    assert_eq!(opcodes(&events_in(&messages, hold)), [0, 1]);
}

#[test]
fn a_motion_over_the_grabbed_surface_follows_its_new_corner() {
    let mut pointing = clicking();

    pointing
        .client
        .pointer_moves_over(pointing.surface, (10.0, 10.0), (15.0, 17.0));

    let events = pointing.events();
    assert_eq!(opcodes(&events), [MOTION, FRAME]);
    assert_eq!(events[0].1[1..], [5 * 256, 7 * 256]);
}

#[test]
fn a_pointer_that_goes_nowhere_during_a_click_does_not_leave_the_surface() {
    let mut pointing = clicking();

    pointing.client.pointer_leaves();

    assert!(!opcodes(&pointing.events()).contains(&LEAVE));
    assert!(pointing.with(|pointer, _| pointer.current_focus()).is_some());
}

#[test]
fn the_click_grab_can_be_printed() {
    let mut pointing = clicking();

    let text = pointing.with(|pointer, _| {
        pointer.with_grab(|_, grab| {
            let click = grab.downcast_ref::<ClickGrab<FuzzState>>().expect("a click grab");
            format!("{click:?}")
        })
    });

    let text = text.unwrap();
    assert!(text.starts_with("ClickGrab"), "{text}");
    assert!(text.contains("start_data"), "{text}");
}
