// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The tools of a seat: how they are announced, and to whom

use super::*;

const TYPE: u16 = 0;
const HARDWARE_SERIAL: u16 = 1;
const HARDWARE_ID_WACOM: u16 = 2;
const CAPABILITY: u16 = 3;
const DONE: u16 = 4;
const REMOVED: u16 = 5;
const PROXIMITY_IN: u16 = 6;
const DOWN: u16 = 8;
const FRAME: u16 = 18;
const TILT: u32 = 1;
const PRESSURE: u32 = 2;
const DISTANCE: u32 = 3;
const ROTATION: u32 = 4;
const SLIDER: u32 = 5;
const WHEEL: u32 = 6;

fn tool_of(tool_type: TabletToolType, capabilities: TabletToolCapabilities) -> TabletToolDescriptor {
    TabletToolDescriptor {
        tool_type,
        hardware_serial: 1,
        hardware_id_wacom: 2,
        capabilities,
    }
}

#[test]
fn a_tool_is_announced_with_its_type_its_serials_and_its_capabilities() {
    let mut desk = Desk::new();
    desk.client.add_tool(&pen());
    let messages = desk.client.messages();
    let announced = events_in(&messages, desk.seat);
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].0, TOOL_ADDED);

    assert_eq!(
        events_in(&messages, announced[0].1[0]),
        vec![
            (TYPE, vec![0x140]),
            (HARDWARE_SERIAL, vec![7, 9]),
            (HARDWARE_ID_WACOM, vec![3, 4]),
            (CAPABILITY, vec![PRESSURE]),
            (CAPABILITY, vec![TILT]),
            (DONE, vec![]),
        ]
    );
    assert_eq!(desk.client.tablet_counts(), (0, 1));
}

#[test]
fn every_type_of_tool_has_the_type_of_the_protocol() {
    let types = [
        (TabletToolType::Pen, 0x140),
        (TabletToolType::Eraser, 0x141),
        (TabletToolType::Brush, 0x142),
        (TabletToolType::Pencil, 0x143),
        (TabletToolType::Airbrush, 0x144),
        (TabletToolType::Mouse, 0x146),
        (TabletToolType::Lens, 0x147),
        // the types the protocol has no name for are a pen
        (TabletToolType::Totem, 0x140),
        (TabletToolType::Unknown, 0x140),
    ];
    for (tool_type, wire) in types {
        let mut desk = Desk::new();
        desk.client
            .add_tool(&tool_of(tool_type, TabletToolCapabilities::empty()));
        let messages = desk.client.messages();
        let tool = events_in(&messages, desk.seat)[0].1[0];
        assert_eq!(events_in(&messages, tool)[0], (TYPE, vec![wire]), "{tool_type:?}");
    }
}

#[test]
fn every_capability_of_a_tool_is_announced() {
    let mut desk = Desk::new();
    desk.client
        .add_tool(&tool_of(TabletToolType::Pen, TabletToolCapabilities::all()));
    let messages = desk.client.messages();
    let tool = events_in(&messages, desk.seat)[0].1[0];
    let capabilities: Vec<u32> = events_in(&messages, tool)
        .into_iter()
        .filter(|(opcode, _)| *opcode == CAPABILITY)
        .map(|(_, words)| words[0])
        .collect();
    assert_eq!(
        capabilities,
        vec![PRESSURE, DISTANCE, TILT, SLIDER, ROTATION, WHEEL]
    );
}

#[test]
fn a_tool_with_no_extra_capability_announces_none() {
    let mut desk = Desk::new();
    desk.client
        .add_tool(&tool_of(TabletToolType::Pen, TabletToolCapabilities::empty()));
    let messages = desk.client.messages();
    let tool = events_in(&messages, desk.seat)[0].1[0];
    assert!(
        events_in(&messages, tool)
            .iter()
            .all(|(opcode, _)| *opcode != CAPABILITY)
    );
}

#[test]
fn a_tool_that_was_there_before_the_client_asked_is_announced_on_the_request() {
    let mut client = FuzzClient::new();
    client.add_tool(&pen());
    let manager = client.objects_of("zwp_tablet_manager_v2")[0];
    let wl_seat = client.objects_of("wl_seat")[0];
    let seat = client.make(manager, GET_TABLET_SEAT, &[], &[wl_seat]);
    let messages = client.messages();
    let announced = events_in(&messages, seat);
    assert_eq!(announced.len(), 1);
    assert_eq!(events_in(&messages, announced[0].1[0]).len(), 6);
}

#[test]
fn a_tool_that_is_taken_away_is_removed_for_the_client() {
    let mut desk = Desk::new();
    desk.client.add_tool(&pen());
    let (_, tools) = desk.announced(desk.seat);
    desk.client.remove_tool(&pen());
    assert_eq!(desk.events(tools[0]), vec![(REMOVED, vec![])]);
    assert_eq!(desk.client.tablet_counts(), (0, 0));
}

#[test]
fn a_client_that_asks_while_the_tool_is_in_proximity_is_told_where_it_is() {
    let mut drawing = Drawing::entered(5);
    drawing.desk.client.tool_down(&pen(), 6);
    drawing.desk.client.messages();

    let second = drawing.desk.another_seat();
    let messages = drawing.desk.client.messages();
    let tools: Vec<u32> = events_in(&messages, second)
        .into_iter()
        .filter(|(opcode, _)| *opcode == TOOL_ADDED)
        .map(|(_, words)| words[0])
        .collect();
    let tablets: Vec<u32> = events_in(&messages, second)
        .into_iter()
        .filter(|(opcode, _)| *opcode == TABLET_ADDED)
        .map(|(_, words)| words[0])
        .collect();
    let events = events_in(&messages, tools[0]);
    let opcodes: Vec<u16> = events.iter().map(|(opcode, _)| *opcode).collect();
    assert_eq!(
        opcodes,
        [
            TYPE,
            HARDWARE_SERIAL,
            HARDWARE_ID_WACOM,
            CAPABILITY,
            CAPABILITY,
            DONE,
            PROXIMITY_IN,
            DOWN,
            FRAME
        ]
    );
    assert_eq!(events[6].1, vec![5, tablets[0], drawing.surface]);
    assert_eq!(events[7].1, vec![6]);
}

#[test]
fn a_client_that_asks_while_the_tool_is_away_is_told_nothing_about_proximity() {
    let mut drawing = Drawing::new();
    let second = drawing.desk.another_seat();
    let messages = drawing.desk.client.messages();
    let tools: Vec<u32> = events_in(&messages, second)
        .into_iter()
        .filter(|(opcode, _)| *opcode == TOOL_ADDED)
        .map(|(_, words)| words[0])
        .collect();
    let opcodes: Vec<u16> = events_in(&messages, tools[0])
        .iter()
        .map(|(opcode, _)| *opcode)
        .collect();
    assert_eq!(
        opcodes,
        [
            TYPE,
            HARDWARE_SERIAL,
            HARDWARE_ID_WACOM,
            CAPABILITY,
            CAPABILITY,
            DONE
        ]
    );
}
