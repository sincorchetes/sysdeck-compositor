// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The target of tablet tool events

use super::*;

/// Trait representing object that can receive tablet tool interactions
pub trait TabletToolTarget<D>: IsAlive + fmt::Debug + Send
where
    D: TabletSeatHandler + SeatHandler,
{
    /// A tool has entered proximity above this target.
    ///
    /// This event can be received when the tool has moved from one target to another, or when the
    /// tool has come back into proximity above the target.
    fn proximity_in(
        &self,
        seat: &Seat<D>,
        data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        tablet: &Tablet,
        serial: Serial,
    );

    /// A tool has left this target.
    fn proximity_out(&self, seat: &Seat<D>, data: &mut D, tool_descriptor: &TabletToolDescriptor);

    /// The tool is in contact with the surface of the tablet.
    fn down(&self, seat: &Seat<D>, data: &mut D, tool_descriptor: &TabletToolDescriptor, event: &DownEvent);
    /// The tool is no longer in contact with the surface of the tablet.
    fn up(&self, seat: &Seat<D>, data: &mut D, tool_descriptor: &TabletToolDescriptor, event: &UpEvent);

    /// A tool has moved over this target.
    fn motion(
        &self,
        seat: &Seat<D>,
        data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        event: &MotionEvent,
    );

    /// One or more of the tool axis has changed.
    fn axis(&self, seat: &Seat<D>, data: &mut D, tool_descriptor: &TabletToolDescriptor, frame: AxisFrame);

    /// One of the tool button has changed state.
    fn button(
        &self,
        seat: &Seat<D>,
        data: &mut D,
        tool_descriptor: &TabletToolDescriptor,
        event: &ButtonEvent,
    );

    /// End of a tablet tool frame.
    fn frame(&self, seat: &Seat<D>, data: &mut D, tool_descriptor: &TabletToolDescriptor, time: InputTime);
}
