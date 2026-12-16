// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The down tablet tool grab.

use super::*;

/// A down grab, basic grab started when a user touch the tablet with a tool above a surface, to
/// maintain it focused until the user lift the tool.
pub struct DownGrab<D: TabletSeatHandler> {
    pub(super) start_data: GrabStartData<D>,
    pub(super) focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
}

impl<D: TabletSeatHandler> DownGrab<D> {
    pub(in crate::input) fn new(start_data: GrabStartData<D>) -> Self {
        Self {
            focus: start_data.focus.clone(),
            start_data,
        }
    }
}

impl<D: TabletSeatHandler + 'static> fmt::Debug for DownGrab<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DownGrab")
            .field("start_data", &self.start_data)
            .finish()
    }
}

impl<D: TabletSeatHandler + 'static> TabletToolGrab<D> for DownGrab<D> {
    fn start_data(&self) -> &GrabStartData<D> {
        &self.start_data
    }

    fn proximity_in(
        &mut self,
        data: &mut D,
        handle: &mut TabletToolInnerHandle<'_, D>,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &ProximityInEvent,
    ) {
        handle.proximity_in(data, focus, event);
    }

    fn proximity_out(
        &mut self,
        data: &mut D,
        handle: &mut TabletToolInnerHandle<'_, D>,
        event: &ProximityOutEvent,
    ) {
        handle.proximity_out(data, event);
        handle.unset_grab(self, data, event.serial, event.time, false);
    }

    fn motion(
        &mut self,
        data: &mut D,
        handle: &mut TabletToolInnerHandle<'_, D>,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        if let (Some((new_target, new_location)), Some((grab_target, grab_location))) =
            (&focus, self.focus.as_mut())
        {
            if *new_target == *grab_target {
                *grab_location = *new_location;
            }
        }
        handle.motion(data, self.focus.clone(), event);
    }

    fn down(&mut self, data: &mut D, handle: &mut TabletToolInnerHandle<'_, D>, event: &DownEvent) {
        handle.down(data, event);
    }

    fn up(&mut self, data: &mut D, handle: &mut TabletToolInnerHandle<'_, D>, event: &UpEvent) {
        handle.up(data, event);
        handle.unset_grab(self, data, event.serial, event.time, true);
    }

    fn button(&mut self, data: &mut D, handle: &mut TabletToolInnerHandle<'_, D>, event: &ButtonEvent) {
        handle.button(data, event);
    }

    fn axis(&mut self, data: &mut D, handle: &mut TabletToolInnerHandle<'_, D>, frame: AxisFrame) {
        handle.axis(data, frame);
    }

    fn frame(&mut self, data: &mut D, handle: &mut TabletToolInnerHandle<'_, D>, time: InputTime) {
        handle.frame(data, time);
    }

    fn unset(&mut self, _data: &mut D) {}
}
