// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The tablet tool events that a surface receives

use super::*;

impl<D> TabletToolTarget<D> for WlSurface
where
    D: TabletSeatHandler + 'static,
{
    fn proximity_in(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        tablet: &Tablet,
        serial: Serial,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.proximity_in::<D>(self, tablet, serial);
        }
    }

    fn proximity_out(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.proximity_out::<D>(self);
        }
    }

    fn down(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        event: &DownEvent,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.down::<D>(self, event);
        }
    }

    fn up(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        _event: &UpEvent,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.up::<D>(self);
        }
    }

    fn motion(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        event: &MotionEvent,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.motion::<D>(self, event);
        }
    }

    fn axis(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        frame: AxisFrame,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.axis::<D>(self, frame);
        }
    }

    fn button(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        event: &ButtonEvent,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.button::<D>(self, event);
        }
    }

    fn frame(
        &self,
        seat: &crate::input::Seat<D>,
        _data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        time: InputTime,
    ) {
        let tablet_seat = seat.tablet_seat();

        if let Some(tool) = tablet_seat.get_tool(tool_descriptor) {
            tool.arc.wp_tablet_tool.frame::<D>(self, time);
        }
    }
}
