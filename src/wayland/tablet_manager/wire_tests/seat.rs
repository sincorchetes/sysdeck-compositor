// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The tablets of a seat, and who is told about them

use super::*;
use crate::wayland::wire::string_of;

const SEAT_DESTROY: u16 = 0;
const NAME: u16 = 0;
const ID: u16 = 1;
const PATH: u16 = 2;
const DONE: u16 = 3;
const REMOVED: u16 = 4;
const TABLET_DESTROY: u16 = 0;

#[test]
fn a_tablet_is_announced_with_its_name_its_usb_id_and_its_path() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&tablet());
    let messages = desk.client.messages();
    let announced = events_in(&messages, desk.seat);
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].0, TABLET_ADDED);

    let events = events_in(&messages, announced[0].1[0]);
    assert_eq!(
        events.iter().map(|(opcode, _)| *opcode).collect::<Vec<_>>(),
        [NAME, ID, PATH, DONE]
    );
    assert_eq!(string_of(&events[0].1), "Tablet");
    assert_eq!(events[1].1, vec![0x1234, 0x5678]);
    assert_eq!(string_of(&events[2].1), "/sys/tablet");
    assert_eq!(desk.client.tablet_counts(), (1, 0));
}

#[test]
fn a_tablet_without_a_usb_id_or_a_path_has_only_a_name() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&TabletDescriptor {
        name: "Plain".to_string(),
        usb_id: None,
        syspath: None,
    });
    let messages = desk.client.messages();
    let tablet = events_in(&messages, desk.seat)[0].1[0];
    let events = events_in(&messages, tablet);
    assert_eq!(
        events.iter().map(|(opcode, _)| *opcode).collect::<Vec<_>>(),
        [NAME, DONE]
    );
    assert_eq!(string_of(&events[0].1), "Plain");
}

#[test]
fn a_tablet_that_was_there_before_the_client_asked_is_announced_on_the_request() {
    let mut client = FuzzClient::new();
    client.add_tablet(&tablet());
    let manager = client.objects_of("zwp_tablet_manager_v2")[0];
    let wl_seat = client.objects_of("wl_seat")[0];
    let seat = client.make(manager, GET_TABLET_SEAT, &[], &[wl_seat]);
    let messages = client.messages();
    let announced = events_in(&messages, seat);
    assert_eq!(announced.len(), 1);
    assert_eq!(events_in(&messages, announced[0].1[0]).len(), 4);
}

#[test]
fn every_tablet_seat_of_the_client_is_told() {
    let mut desk = Desk::new();
    let second = desk.another_seat();
    desk.client.messages();
    desk.client.add_tablet(&tablet());
    let messages = desk.client.messages();
    assert_eq!(events_in(&messages, desk.seat).len(), 1);
    assert_eq!(events_in(&messages, second).len(), 1);
}

#[test]
fn a_tablet_that_is_taken_away_is_removed_for_the_client() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&tablet());
    let (tablets, _) = desk.announced(desk.seat);
    desk.client.messages();
    desk.client.remove_tablet(&tablet());
    assert_eq!(desk.events(tablets[0]), vec![(REMOVED, vec![])]);
    assert_eq!(desk.client.tablet_counts(), (0, 0));
}

#[test]
fn a_tablet_added_again_is_a_new_one_and_the_old_one_is_removed() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&tablet());
    let (first, _) = desk.announced(desk.seat);
    desk.client.add_tablet(&tablet());
    let messages = desk.client.messages();
    let announced = events_in(&messages, desk.seat);
    assert_eq!(announced.len(), 1);
    assert_ne!(announced[0].1[0], first[0]);
    assert_eq!(events_in(&messages, first[0]), vec![(REMOVED, vec![])]);
    assert_eq!(desk.client.tablet_counts(), (1, 0));
}

#[test]
fn a_tablet_seat_that_was_destroyed_hears_nothing() {
    let mut desk = Desk::new();
    desk.client.send(desk.seat, SEAT_DESTROY, &[]);
    desk.client.messages();
    desk.client.add_tablet(&tablet());
    assert!(desk.client.messages().is_empty());
    assert!(desk.client.protocol_error().is_none());
}

#[test]
fn a_tablet_that_was_destroyed_by_the_client_hears_nothing_when_it_goes() {
    let mut desk = Desk::new();
    desk.client.add_tablet(&tablet());
    let (tablets, _) = desk.announced(desk.seat);
    desk.client.send(tablets[0], TABLET_DESTROY, &[]);
    desk.client.messages();
    desk.client.remove_tablet(&tablet());
    assert!(desk.client.messages().is_empty());
    assert!(desk.client.protocol_error().is_none());
}

#[test]
fn the_tablet_seat_outlives_the_manager() {
    let mut desk = Desk::new();
    desk.client.send(desk.manager, MANAGER_DESTROY, &[]);
    desk.client.add_tablet(&tablet());
    assert_eq!(desk.events(desk.seat).len(), 1);
    assert!(desk.client.protocol_error().is_none());
}
