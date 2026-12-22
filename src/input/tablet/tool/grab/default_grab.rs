// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The default tablet tool grab.

use super::*;

/// Tablet Tool default grab.
#[derive(Debug)]
pub struct DefaultGrab;

impl<D: TabletSeatHandler + 'static> TabletToolGrab<D> for DefaultGrab {
    fn start_data(&self) -> &GrabStartData<D> {
        unreachable!();
    }

    fn motion(
        &mut self,
        data: &mut D,
        handle: &mut TabletToolInnerHandle<'_, D>,
        focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, focus, event);
    }

    fn down(&mut self, data: &mut D, handle: &mut TabletToolInnerHandle<'_, D>, event: &DownEvent) {
        handle.down(data, event);

        let grab = data.down_grab(GrabStartData {
            focus: handle.current_focus(),
            trigger: GrabTrigger::Tip,
            location: handle.current_location(),
        });
        handle.set_grab(self, data, event.time, event.serial, Focus::Keep, grab);
    }

    fn unset(&mut self, _data: &mut D) {}
}
