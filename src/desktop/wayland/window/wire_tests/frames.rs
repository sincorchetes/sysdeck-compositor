// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The frame callbacks a window sends to its surfaces and its popups

use std::time::Duration;

use super::*;

const SURFACE_FRAME: u16 = 3;
const CALLBACK_DONE: u16 = 0;

/// A frame callback the client asked for on `surface`, and what the window sends at `millis`
fn frame_sent_at(
    windowed: &mut Windowed,
    surface: u32,
    millis: u64,
    on_the_output: bool,
) -> Vec<(u16, Vec<u32>)> {
    let output = windowed.menus.shell.client.layer_output();
    let callback = windowed.menus.shell.client.make(surface, SURFACE_FRAME, &[], &[]);
    windowed.menus.shell.client.send(surface, SURFACE_COMMIT, &[]);
    windowed.menus.shell.client.messages();
    windowed.window.send_frame(
        &output,
        Duration::from_millis(millis),
        Some(Duration::from_secs(1)),
        |_, _| on_the_output.then(|| output.clone()),
    );
    events_in(&windowed.menus.shell.client.messages(), callback)
}

#[test]
fn a_window_on_the_output_is_sent_the_frame_it_asked_for_every_time() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let surface = windowed.menus.window.surface;

    assert_eq!(
        frame_sent_at(&mut windowed, surface, 100, true),
        vec![(CALLBACK_DONE, vec![100])]
    );
    assert_eq!(
        frame_sent_at(&mut windowed, surface, 200, true),
        vec![(CALLBACK_DONE, vec![200])]
    );
}

#[test]
fn a_window_on_no_output_is_sent_the_frame_only_when_it_is_overdue() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let surface = windowed.menus.window.surface;

    assert_eq!(
        frame_sent_at(&mut windowed, surface, 100, false),
        vec![(CALLBACK_DONE, vec![100])]
    );
    assert_eq!(frame_sent_at(&mut windowed, surface, 600, false), vec![]);
    assert_eq!(
        frame_sent_at(&mut windowed, surface, 2000, false),
        vec![(CALLBACK_DONE, vec![2000])]
    );
}

#[test]
fn a_window_without_a_buffer_is_sent_no_frame() {
    let mut windowed = Windowed::new();
    let surface = windowed.menus.window.surface;

    assert_eq!(frame_sent_at(&mut windowed, surface, 100, true), vec![]);
}

#[test]
fn a_popup_of_a_window_is_sent_its_frame_with_the_window() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let (popup, kind) = windowed.menus.menu();
    windowed.menus.map(popup, &kind, (100, 200));

    assert_eq!(
        frame_sent_at(&mut windowed, popup.surface, 100, true),
        vec![(CALLBACK_DONE, vec![100])]
    );
}
