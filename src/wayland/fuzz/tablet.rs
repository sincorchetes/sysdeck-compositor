// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The graphics tablet driven by hand, for the tests

use wayland_server::protocol::wl_surface::WlSurface;

use super::client::FuzzClient;
use crate::{
    backend::input::{ButtonState, InputTime, TabletToolDescriptor},
    input::tablet::{
        TabletDescriptor, TabletSeat, TabletSeatTrait,
        tool::{
            AxisFrame, ButtonEvent, DownEvent, MotionEvent, ProximityInEvent, ProximityOutEvent,
            TabletToolHandle, UpEvent,
        },
    },
    utils::{Logical, Point, Serial},
};

/// Where a tool is: the surface it is over, the origin of the surface and the place of the tool
#[derive(Clone, Copy, Debug)]
pub(crate) struct Over {
    pub(crate) surface: u32,
    pub(crate) origin: (f64, f64),
    pub(crate) location: (f64, f64),
}

fn time() -> InputTime {
    InputTime::from_millis(9)
}

fn point(xy: (f64, f64)) -> Point<f64, Logical> {
    xy.into()
}

#[cfg(test)]
impl FuzzClient {
    fn focus(&self, over: Option<Over>) -> Option<(WlSurface, Point<f64, Logical>)> {
        over.map(|over| (self.resource::<WlSurface>(over.surface), point(over.origin)))
    }

    /// The compositor adds a tablet to the seat and shows it to the clients
    pub(crate) fn add_tablet(&mut self, descriptor: &TabletDescriptor) {
        let handle = self.display.handle();
        self.selection_seat()
            .tablet_seat()
            .add_wp_tablet(&handle, descriptor);
    }

    /// The compositor takes a tablet away
    pub(crate) fn remove_tablet(&mut self, descriptor: &TabletDescriptor) {
        self.selection_seat().tablet_seat().remove_tablet(descriptor);
    }

    /// The compositor adds a tool to the seat and shows it to the clients
    pub(crate) fn add_tool(&mut self, descriptor: &TabletToolDescriptor) {
        let handle = self.display.handle();
        self.selection_seat()
            .tablet_seat()
            .add_wp_tool(&mut self.state, &handle, descriptor);
    }

    /// The compositor takes a tool away
    pub(crate) fn remove_tool(&mut self, descriptor: &TabletToolDescriptor) {
        self.selection_seat().tablet_seat().remove_tool(descriptor);
    }

    /// The cursor images the compositor was asked to show for the tools, oldest first
    pub(crate) fn tablet_cursor_images(&self) -> Vec<crate::input::pointer::CursorImageStatus> {
        self.state.input.tablet_cursor.clone()
    }

    /// How many tablets and tools the seat has
    pub(crate) fn tablet_counts(&self) -> (usize, usize) {
        let seat = self.selection_seat().tablet_seat();
        (seat.count_tablets(), seat.count_tools())
    }

    /// The tool comes into proximity of a tablet, over a surface of the client or over nothing
    pub(crate) fn tool_enters(
        &mut self,
        tool: &TabletToolDescriptor,
        tablet: &TabletDescriptor,
        over: Option<Over>,
        serial: u32,
    ) {
        let seat = self.selection_seat().tablet_seat();
        let handle = seat.get_tool(tool).expect("the tool");
        let tablet = seat.get_tablet(tablet).expect("the tablet");
        let focus = self.focus(over);
        let location = over.map_or((0.0, 0.0), |over| over.location);
        handle.proximity_in(
            &mut self.state,
            focus,
            tablet,
            &ProximityInEvent {
                location: point(location),
                axis: None,
                serial: Serial::from(serial),
                time: time(),
            },
        );
    }

    /// The tool leaves the proximity of its tablet
    pub(crate) fn tool_leaves(&mut self, tool: &TabletToolDescriptor, serial: u32) {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        handle.proximity_out(
            &mut self.state,
            &ProximityOutEvent {
                serial: Serial::from(serial),
                time: time(),
            },
        );
    }

    /// The tool moves, over a surface of the client or over nothing
    pub(crate) fn tool_moves(&mut self, tool: &TabletToolDescriptor, over: Option<Over>, serial: u32) {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        let focus = self.focus(over);
        let location = over.map_or((0.0, 0.0), |over| over.location);
        handle.motion(
            &mut self.state,
            focus,
            &MotionEvent {
                location: point(location),
                serial: Serial::from(serial),
                time: time(),
            },
        );
    }

    /// The tip of the tool touches the tablet
    pub(crate) fn tool_down(&mut self, tool: &TabletToolDescriptor, serial: u32) {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        handle.down(
            &mut self.state,
            &DownEvent {
                serial: Serial::from(serial),
                time: time(),
            },
        );
    }

    /// The tip of the tool leaves the tablet
    pub(crate) fn tool_up(&mut self, tool: &TabletToolDescriptor, serial: u32) {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        handle.up(
            &mut self.state,
            &UpEvent {
                serial: Serial::from(serial),
                time: time(),
            },
        );
    }

    /// A button of the tool goes down or up
    pub(crate) fn tool_button(
        &mut self,
        tool: &TabletToolDescriptor,
        button: u32,
        pressed: bool,
        serial: u32,
    ) {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        handle.button(
            &mut self.state,
            &ButtonEvent {
                serial: Serial::from(serial),
                button,
                state: if pressed {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                },
                time: time(),
            },
        );
    }

    /// The axes of the tool change
    pub(crate) fn tool_axes(&mut self, tool: &TabletToolDescriptor, frame: AxisFrame) {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        handle.axis(&mut self.state, frame);
    }

    /// The events of the tool so far are one frame
    pub(crate) fn tool_frame(&mut self, tool: &TabletToolDescriptor) {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        handle.frame(&mut self.state, time());
    }

    /// Runs `f` with the handle of the tool and the state of the compositor
    pub(crate) fn with_tool<T>(
        &mut self,
        tool: &TabletToolDescriptor,
        f: impl FnOnce(&TabletToolHandle<super::state::FuzzState>, &mut super::state::FuzzState) -> T,
    ) -> T {
        let handle = self
            .selection_seat()
            .tablet_seat()
            .get_tool(tool)
            .expect("the tool");
        f(&handle, &mut self.state)
    }

    /// The tablet seat of the seat of the client
    pub(crate) fn tablet_seat(&self) -> TabletSeat<super::state::FuzzState> {
        self.selection_seat().tablet_seat()
    }

    /// Where the compositor knows the tool is, if it is in proximity of a tablet
    pub(crate) fn tool_location(&self, tool: &TabletToolDescriptor) -> Option<(f64, f64)> {
        let handle = self.selection_seat().tablet_seat().get_tool(tool)?;
        handle.current_location().map(|point| (point.x, point.y))
    }
}
