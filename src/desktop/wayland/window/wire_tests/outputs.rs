// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The outputs a window is told it is on, from the overlap of its boxes with them

use super::*;
use crate::desktop::space::SpaceElement;

const SURFACE_ENTER: u16 = 0;
const SURFACE_LEAVE: u16 = 1;

fn opcodes(windowed: &mut Windowed, surface: u32) -> Vec<u16> {
    events_in(&windowed.menus.shell.client.messages(), surface)
        .iter()
        .map(|(opcode, _)| *opcode)
        .collect()
}

#[test]
fn a_window_that_overlaps_an_output_is_told_it_entered_once() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    windowed.menus.shell.client.messages();
    let output = windowed.menus.shell.client.layer_output();
    let surface = windowed.menus.window.surface;

    windowed.window.output_enter(&output, rect(0, 0, 100, 100));
    assert_eq!(opcodes(&mut windowed, surface), [SURFACE_ENTER]);

    windowed.window.refresh();
    assert_eq!(opcodes(&mut windowed, surface), [], "it is told once");
}

#[test]
fn a_window_that_does_not_overlap_an_output_is_not_told_it_entered() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    windowed.menus.shell.client.messages();
    let output = windowed.menus.shell.client.layer_output();
    let surface = windowed.menus.window.surface;

    windowed.window.output_enter(&output, rect(500, 500, 10, 10));

    assert_eq!(opcodes(&mut windowed, surface), []);
}

#[test]
fn a_window_that_leaves_an_output_is_told_so_and_forgets_it() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let output = windowed.menus.shell.client.layer_output();
    let surface = windowed.menus.window.surface;
    windowed.window.output_enter(&output, rect(0, 0, 100, 100));
    windowed.menus.shell.client.messages();

    windowed.window.output_leave(&output);
    assert_eq!(opcodes(&mut windowed, surface), [SURFACE_LEAVE]);

    windowed.window.refresh();
    assert_eq!(
        opcodes(&mut windowed, surface),
        [],
        "a refresh does not bring it back"
    );
}

#[test]
fn the_popup_of_a_window_is_told_about_the_output_from_where_it_is_in_the_window() {
    let mut windowed = Windowed::new();
    windowed.show(16, 16);
    let (popup, kind) = windowed.menus.menu();
    windowed.menus.map(popup, &kind, (100, 200));
    windowed.menus.shell.client.messages();
    let output = windowed.menus.shell.client.layer_output();

    // the part of the output that is over the popup and not over the window
    windowed.window.output_enter(&output, rect(100, 200, 10, 10));

    let messages = windowed.menus.shell.client.messages();
    assert_eq!(events_in(&messages, popup.surface).len(), 1);
    assert_eq!(events_in(&messages, windowed.menus.window.surface), vec![]);

    windowed.window.output_leave(&output);
    let messages = windowed.menus.shell.client.messages();
    assert_eq!(
        events_in(&messages, popup.surface).len(),
        1,
        "the popup is told it left"
    );
}
