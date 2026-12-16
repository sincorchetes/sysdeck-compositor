// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the tablet tool handle

use super::*;
use crate::{
    backend::input::{TabletToolCapabilities, TabletToolType},
    input::tablet::{TabletDescriptor, TabletSeatTrait},
    utils::SERIAL_COUNTER,
    wayland::test_support::{TestServer, within_a_few_seconds},
};

fn proximity_in_event() -> ProximityInEvent {
    ProximityInEvent {
        location: (10.0, 10.0).into(),
        axis: None,
        serial: SERIAL_COUNTER.next_serial(),
        time: InputTime::from_millis(1),
    }
}

#[test]
fn a_second_proximity_in_without_a_proximity_out_does_not_hang() {
    let outcome = within_a_few_seconds(|| {
        let mut server = TestServer::new();
        let seat = server.state.seat_state.new_seat("seat0");
        let tablet_seat = seat.tablet_seat();
        let tablet = tablet_seat.add_tablet(&TabletDescriptor {
            name: "tablet".into(),
            usb_id: None,
            syspath: None,
        });
        let tool = tablet_seat.add_tool(&TabletToolDescriptor {
            tool_type: TabletToolType::Pen,
            hardware_serial: 1,
            hardware_id_wacom: 1,
            capabilities: TabletToolCapabilities::empty(),
        });

        tool.proximity_in(&mut server.state, None, tablet.clone(), &proximity_in_event());
        // the same tool reports it came close again with no report that it went away in between,
        // which a device that is unplugged and plugged again can do
        tool.proximity_in(&mut server.state, None, tablet.clone(), &proximity_in_event());

        tool.current_tablet().is_some()
    });

    assert_eq!(outcome, Some(true), "the second proximity in never returns");
}
