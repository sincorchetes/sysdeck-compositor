// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the grab of a popup passes on to the client, and which keyboard grab it ends with the pointer one

use super::{pointer_grab::Grabbed, *};
use crate::{input::pointer::Focus, wayland::fuzz::FuzzState};

/// Installs the grabs of the pointer and the keyboard of `grab`, the keyboard one with its own serial
fn install(menus: &mut Menus, grab: &PopupGrab<FuzzState>, keyboard_serial: u32) {
    let (keyboard, pointer) = (PopupKeyboardGrab::new(grab), PopupPointerGrab::new(grab));
    menus
        .shell
        .client
        .with_keyboard(|handle, data| handle.set_grab(data, keyboard, serial(keyboard_serial)));
    menus.shell.client.with_pointer(|handle, data| {
        handle.set_grab(data, pointer, serial(grab.serial().into()), Focus::Keep)
    });
}

#[test]
fn a_keyboard_grab_that_belongs_to_another_grab_is_left_when_the_popup_is_dismissed() {
    let mut menus = Menus::new();
    let (popup, kind) = menus.menu();
    menus.map(popup, &kind, (7, 9));
    let seat = menus.shell.client.seat();
    let grab = menus
        .manager
        .grab_popup::<FuzzState>(menus.root(), kind, &seat, serial(5))
        .expect("a grab");
    install(&mut menus, &grab, 99);

    menus.shell.client.pointer_leaves();
    menus.shell.client.pointer_button(true, 7);

    assert!(!menus.shell.client.with_pointer(|handle, _| handle.is_grabbed()));
    assert!(
        menus.shell.client.with_keyboard(|handle, _| handle.is_grabbed()),
        "the keyboard grab has a serial of its own"
    );
}

#[test]
fn the_keyboard_grab_of_the_popup_below_is_ended_with_the_one_of_a_nested_popup() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let seat = menus.shell.client.seat();
    let _first_grab = menus
        .manager
        .grab_popup::<FuzzState>(menus.root(), first_kind, &seat, serial(5))
        .expect("a grab");
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    let grab = menus
        .manager
        .grab_popup::<FuzzState>(menus.root(), second_kind, &seat, serial(6))
        .expect("a nested grab");
    // the keyboard is held with the serial of the grab below, the pointer with that of the nested one
    install(&mut menus, &grab, 5);

    menus.shell.client.pointer_leaves();
    menus.shell.client.pointer_button(true, 7);

    assert!(!menus.shell.client.with_keyboard(|handle, _| handle.is_grabbed()));
}

/// The objects of a client that tell it what the pointer does besides moving
struct Watching {
    relative: u32,
    swipe: u32,
    pinch: u32,
    hold: u32,
}

fn watch(grabbed: &mut Grabbed) -> Watching {
    let client = &mut grabbed.menus.shell.client;
    let seat = client.objects_of("wl_seat")[0];
    let pointer = client.make(seat, 0, &[], &[]);
    let relatives = client.objects_of("zwp_relative_pointer_manager_v1")[0];
    let relative = client.make(relatives, 1, &[], &[pointer]);
    let gestures = client.objects_of("zwp_pointer_gestures_v1")[0];
    let watching = Watching {
        relative,
        swipe: client.make(gestures, 0, &[], &[pointer]),
        pinch: client.make(gestures, 1, &[], &[pointer]),
        hold: client.make(gestures, 3, &[], &[pointer]),
    };
    client.pointer_moves(grabbed.popup.surface, 3.0, 3.0);
    client.messages();
    watching
}

#[test]
fn the_relative_motion_the_scrolls_and_the_gestures_reach_the_client_through_the_grab() {
    let mut grabbed = Grabbed::new();
    let watching = watch(&mut grabbed);
    let client = &mut grabbed.menus.shell.client;

    client.relative_motion(grabbed.popup.surface, (2.0, 3.0), (4.0, 5.0), 1);
    client.pointer_scrolls(
        crate::input::pointer::AxisFrame::new(crate::backend::input::InputTime::from_millis(2))
            .value(crate::backend::input::Axis::Vertical, 3.0),
    );
    client.swipe_begin(2, 3);
    client.swipe_update(1.0, 2.0);
    client.swipe_end(3, false);
    client.pinch_begin(4, 2);
    client.pinch_update(1.0, 2.0, 1.5, 10.0);
    client.pinch_end(5, false);
    client.hold_begin(6, 1);
    client.hold_end(7, false);

    let messages = client.messages();
    let events = |object| crate::wayland::wire::events_in(&messages, object);
    assert_eq!(events(watching.relative).len(), 1);
    assert_eq!(events(watching.swipe).len(), 3);
    assert_eq!(events(watching.pinch).len(), 3);
    assert_eq!(events(watching.hold).len(), 2);
}

#[test]
fn the_frame_and_the_scroll_of_the_pointer_reach_the_client_through_the_grab() {
    let mut grabbed = Grabbed::new();
    watch(&mut grabbed);
    let client = &mut grabbed.menus.shell.client;
    let pointer = client.objects_of("wl_pointer")[0];

    client.pointer_scrolls(
        crate::input::pointer::AxisFrame::new(crate::backend::input::InputTime::from_millis(2))
            .value(crate::backend::input::Axis::Vertical, 3.0),
    );

    let events = crate::wayland::wire::events_in(&client.messages(), pointer);
    let codes: Vec<_> = events.iter().map(|(opcode, _)| *opcode).collect();
    assert!(codes.contains(&4), "an axis event: {codes:?}");
    assert_eq!(codes.last(), Some(&5), "ends with a frame");
}
