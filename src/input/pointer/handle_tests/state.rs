// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The location, the focus and the last enter of a pointer, and what moving it tells a client

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use wayland_server::Resource;

use super::*;

const BTN_LEFT: u32 = 0x110;

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn the_location_is_the_last_motion_and_can_be_set_without_telling_anyone() {
    let mut pointing = Pointing::new();
    pointing.client.pointer_moves(pointing.surface, 5.0, 6.0);
    pointing.events();

    assert_eq!(
        pointing.with(|pointer, _| pointer.current_location()),
        (5.0, 6.0).into()
    );

    pointing.with(|pointer, _| pointer.set_location((9.0, 8.0).into()));

    assert_eq!(
        pointing.with(|pointer, _| pointer.current_location()),
        (9.0, 8.0).into()
    );
    assert_eq!(pointing.events(), vec![]);
}

#[test]
fn a_motion_is_told_to_the_client_relative_to_the_corner_of_its_surface() {
    let mut pointing = Pointing::new();

    pointing
        .client
        .pointer_moves_over(pointing.surface, (10.0, 20.0), (15.0, 27.0));

    let events = pointing.events();
    assert_eq!(opcodes(&events), [ENTER, FRAME]);
    assert_eq!(
        events[0].1[2..],
        [5 * 256, 7 * 256],
        "the position inside the surface"
    );
}

#[test]
fn the_focus_and_the_serial_of_the_enter_last_until_the_pointer_leaves() {
    let mut pointing = Pointing::new();
    assert!(pointing.with(|pointer, _| pointer.current_focus()).is_none());
    assert_eq!(pointing.with(|pointer, _| pointer.last_enter()), None);

    pointing.client.pointer_moves(pointing.surface, 5.0, 5.0);
    let focus = pointing
        .with(|pointer, _| pointer.current_focus())
        .expect("a focus");
    assert_eq!(focus.id().protocol_id(), pointing.surface);
    assert_eq!(
        pointing.with(|pointer, _| pointer.last_enter()),
        Some(Serial::from(1))
    );

    pointing.client.pointer_leaves();
    assert!(pointing.with(|pointer, _| pointer.current_focus()).is_none());
    assert_eq!(pointing.with(|pointer, _| pointer.last_enter()), None);
}

#[test]
fn moving_inside_the_surface_is_a_motion_and_to_another_one_leaves_and_enters() {
    let mut pointing = Pointing::new();
    let second = pointing.client.new_surface();
    pointing.client.pointer_moves(pointing.surface, 5.0, 5.0);
    pointing.events();

    pointing.client.pointer_moves(pointing.surface, 6.0, 6.0);
    assert_eq!(opcodes(&pointing.events()), [MOTION, FRAME]);

    pointing.client.pointer_moves(second, 6.0, 6.0);
    let events = pointing.events();
    assert_eq!(opcodes(&events), [LEAVE, FRAME, ENTER, FRAME], "{events:?}");
    assert_eq!(events[0].1[1], pointing.surface);
    assert_eq!(events[2].1[1], second);
}

#[test]
fn a_button_that_is_pressed_grabs_the_pointer_until_it_is_released() {
    let mut pointing = Pointing::new();
    pointing.client.pointer_moves(pointing.surface, 5.0, 5.0);
    assert!(!pointing.with(|pointer, _| pointer.is_grabbed()));

    pointing.button(BTN_LEFT, true, 7);
    assert!(pointing.with(|pointer, _| pointer.is_grabbed()));
    assert!(pointing.with(|pointer, _| pointer.has_grab(Serial::from(7))));
    assert!(!pointing.with(|pointer, _| pointer.has_grab(Serial::from(8))));
    let start = pointing
        .with(|pointer, _| pointer.grab_start_data())
        .expect("start data");
    assert_eq!(start.button, BTN_LEFT);
    assert_eq!(start.location, (5.0, 5.0).into());

    pointing.button(BTN_LEFT, false, 8);
    assert!(!pointing.with(|pointer, _| pointer.is_grabbed()));
}

#[test]
fn the_pointer_stays_grabbed_while_any_button_is_down() {
    let mut pointing = Pointing::new();
    pointing.client.pointer_moves(pointing.surface, 5.0, 5.0);
    pointing.button(BTN_LEFT, true, 1);
    pointing.button(BTN_LEFT + 1, true, 2);

    pointing.button(BTN_LEFT, false, 3);
    assert!(pointing.with(|pointer, _| pointer.is_grabbed()));

    pointing.button(BTN_LEFT + 1, false, 4);
    assert!(!pointing.with(|pointer, _| pointer.is_grabbed()));
}

#[test]
fn a_handle_is_equal_to_itself_and_hashes_apart_from_another() {
    let mut pointing = Pointing::new();
    let other = PointerHandle::<FuzzState>::new();

    let (same, different, hash_same, hash_other) = pointing.with(|pointer, _| {
        (
            *pointer == pointer.clone(),
            *pointer == other,
            hash_of(pointer),
            hash_of(&other),
        )
    });

    assert!(same);
    assert!(!different);
    assert_ne!(hash_same, hash_other);
}

#[test]
fn the_pointer_and_its_parts_can_be_printed() {
    let mut pointing = Pointing::new();
    pointing.client.pointer_moves(pointing.surface, 5.0, 5.0);
    pointing.button(BTN_LEFT, true, 1);

    let text = pointing.with(|pointer, _| format!("{pointer:?}"));
    let grab = pointing.with(|pointer, _| format!("{:?}", pointer.grab_start_data().unwrap()));

    assert!(text.starts_with("PointerHandle"), "{text}");
    assert!(text.contains("PointerInternal"), "{text}");
    assert!(text.contains("pressed_buttons"), "{text}");
    assert!(grab.starts_with("GrabStartData"), "{grab}");
    assert!(grab.contains("button"), "{grab}");
}
