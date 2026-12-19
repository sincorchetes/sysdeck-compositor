// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The touch points on their way to the client, and the grab a touch starts

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use super::*;

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn a_touch_point_is_told_to_the_client_relative_to_the_corner_of_its_surface() {
    let mut touching = Touching::new();

    touching
        .client
        .touch_down_over(touching.surface, (10.0, 20.0), 3, (15.0, 27.0));

    let events = touching.events();
    assert_eq!(opcodes(&events), [DOWN]);
    assert_eq!(events[0].1[3..], [3, 5 * 256, 7 * 256]);
}

#[test]
fn a_touch_point_that_moves_is_told_relative_to_the_corner_it_went_down_on() {
    let mut touching = Touching::new();
    touching
        .client
        .touch_down_over(touching.surface, (10.0, 20.0), 3, (15.0, 27.0));
    touching.events();

    touching.client.touch_moves(touching.surface, 3, 16.0, 28.0);

    let events = touching.events();
    assert_eq!(opcodes(&events), [MOTION]);
    assert_eq!(events[0].1[1..], [3, 6 * 256, 8 * 256]);
}

#[test]
fn a_touch_point_that_goes_up_is_told_once_and_nothing_follows_it_but_the_frame() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    touching.client.touch_frame();
    touching.events();

    touching.client.touch_up(1, 11);
    touching.client.touch_moves(touching.surface, 1, 6.0, 6.0);
    touching.client.touch_frame();

    assert_eq!(opcodes(&touching.events()), [UP, FRAME]);
}

#[test]
fn a_point_that_was_never_down_is_ignored() {
    let mut touching = Touching::new();

    touching.client.touch_up(9, 1);
    touching.client.touch_moves(touching.surface, 9, 1.0, 1.0);
    touching.client.touch_shape_and_orientation(9, 1.0, 1.0, 1.0);

    assert_eq!(touching.events(), vec![]);
}

#[test]
fn the_shape_and_the_orientation_of_a_point_are_told() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    touching.events();

    touching.client.touch_shape_and_orientation(1, 4.0, 2.0, 90.0);

    assert_eq!(opcodes(&touching.events()), [SHAPE, ORIENTATION]);
}

#[test]
fn a_frame_is_told_once_for_all_the_points_that_changed() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    touching.client.touch_down(touching.surface, 2, 6.0, 6.0, 11);

    touching.client.touch_frame();

    assert_eq!(opcodes(&touching.events()), [DOWN, DOWN, FRAME]);
}

#[test]
fn a_frame_without_events_before_it_tells_nothing() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    touching.client.touch_frame();
    touching.events();

    touching.client.touch_frame();

    assert_eq!(touching.events(), vec![]);
}

#[test]
fn a_cancel_is_told_and_ends_the_points() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    touching.events();

    touching.client.touch_cancel();
    touching.client.touch_up(1, 11);

    assert_eq!(opcodes(&touching.events()), [CANCEL]);
    assert!(
        !touching.with(|touch, _| touch.is_grabbed()),
        "the cancel ended the grab"
    );
}

#[test]
fn a_cancel_without_events_before_it_tells_nothing() {
    let mut touching = Touching::new();

    touching.client.touch_cancel();

    assert_eq!(touching.events(), vec![]);
}

#[test]
fn the_grab_of_a_touch_ends_when_the_last_point_goes_up() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    assert!(touching.with(|touch, _| touch.is_grabbed()));
    assert_eq!(
        touching.with(|touch, _| touch.last_down()),
        Some(Serial::from(10))
    );
    touching.client.touch_down(touching.surface, 2, 6.0, 6.0, 11);

    touching.client.touch_up(1, 12);
    assert!(
        touching.with(|touch, _| touch.is_grabbed()),
        "a point is still down"
    );

    touching.client.touch_up(2, 13);
    assert!(!touching.with(|touch, _| touch.is_grabbed()));
    assert_eq!(
        touching.with(|touch, _| touch.last_down()),
        Some(Serial::from(11)),
        "kept after up"
    );
}

#[test]
fn the_grab_of_a_touch_is_known_by_its_serial_and_its_start_data() {
    let mut touching = Touching::new();
    touching
        .client
        .touch_down_over(touching.surface, (10.0, 20.0), 4, (15.0, 27.0));

    assert!(touching.with(|touch, _| touch.has_grab(Serial::from(50))));
    assert!(!touching.with(|touch, _| touch.has_grab(Serial::from(51))));
    let start = touching
        .with(|touch, _| touch.grab_start_data())
        .expect("start data");
    assert_eq!(start.location, (15.0, 27.0).into());
    assert_eq!(start.slot, TouchSlot::from(Some(4)));
    let points = touching.with(|touch, _| {
        touch.with_grab(|_, grab| {
            grab.downcast_ref::<TouchDownGrab<FuzzState>>()
                .map(|grab| grab.touch_points)
        })
    });
    assert_eq!(points, Some(Some(1)));
}

#[test]
fn a_second_point_is_counted_by_the_grab() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    touching.client.touch_down(touching.surface, 2, 6.0, 6.0, 11);

    let points = touching.with(|touch, _| {
        touch.with_grab(|_, grab| {
            grab.downcast_ref::<TouchDownGrab<FuzzState>>()
                .unwrap()
                .touch_points
        })
    });

    assert_eq!(points, Some(2));
}

/// A point that is down on a surface, with no grab: the default grab is the one that gets what follows
fn down_without_a_grab() -> Touching {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);
    touching.with(|touch, data| touch.unset_grab(data));
    touching.client.touch_frame();
    touching.events();
    touching
}

#[test]
fn without_a_grab_a_point_that_goes_up_is_told() {
    let mut touching = down_without_a_grab();

    touching.client.touch_up(1, 11);

    assert_eq!(opcodes(&touching.events()), [UP]);
}

#[test]
fn without_a_grab_a_point_that_moves_is_told() {
    let mut touching = down_without_a_grab();

    touching.client.touch_moves(touching.surface, 1, 6.0, 6.0);

    assert_eq!(opcodes(&touching.events()), [MOTION]);
}

#[test]
fn without_a_grab_the_shape_and_the_orientation_are_told() {
    let mut touching = down_without_a_grab();

    touching.client.touch_shape_and_orientation(1, 4.0, 2.0, 90.0);

    assert_eq!(opcodes(&touching.events()), [SHAPE, ORIENTATION]);
}

#[test]
fn without_a_grab_a_cancel_is_told() {
    let mut touching = down_without_a_grab();
    touching.client.touch_moves(touching.surface, 1, 6.0, 6.0);
    touching.events();

    touching.client.touch_cancel();

    assert_eq!(opcodes(&touching.events()), [CANCEL]);
}

#[test]
fn a_handle_is_equal_to_itself_and_hashes_apart_from_another() {
    let mut touching = Touching::new();
    let other = TouchHandle::<FuzzState>::new(|| Box::new(DefaultGrab));

    let (same, different, hash_same, hash_other) = touching.with(|touch, _| {
        (
            *touch == touch.clone(),
            *touch == other,
            hash_of(touch),
            hash_of(&other),
        )
    });

    assert!(same);
    assert!(!different);
    assert_ne!(hash_same, hash_other);
}

#[test]
fn the_touch_and_its_parts_can_be_printed() {
    let mut touching = Touching::new();
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 10);

    let text = touching.with(|touch, _| format!("{touch:?}"));
    let start = touching.with(|touch, _| format!("{:?}", touch.grab_start_data().unwrap()));
    let grab = touching.with(|touch, _| {
        touch.with_grab(|_, grab| format!("{:?}", grab.downcast_ref::<TouchDownGrab<FuzzState>>().unwrap()))
    });

    assert!(text.starts_with("TouchHandle"), "{text}");
    assert!(text.contains("TouchInternal"), "{text}");
    assert!(text.contains("TouchSlotState"), "{text}");
    assert!(start.starts_with("GrabStartData"), "{start}");
    assert!(grab.unwrap().starts_with("TouchDownGrab"));
}
