// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The pointer grab of a drag and drop

use super::*;

impl<D, S> PointerGrab<D> for DnDGrab<D, S, D::PointerFocus>
where
    D: DndGrabHandler,
    D: SeatHandler,
    <D as SeatHandler>::PointerFocus: DndFocus<D> + 'static,
    D: 'static,
    S: Source,
{
    fn motion(
        &mut self,
        data: &mut D,
        handle: &mut PointerInnerHandle<'_, D>,
        focus: Option<(<D as SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &PointerMotionEvent,
    ) {
        handle.motion(data, self.ptr_focus(), event);

        self.last_position = event.location;

        self.update_focus(data, focus, event.location, event.serial, event.time);
    }

    fn relative_motion(
        &mut self,
        data: &mut D,
        handle: &mut PointerInnerHandle<'_, D>,
        _focus: Option<(<D as SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, self.ptr_focus(), event);
    }

    fn button(&mut self, data: &mut D, handle: &mut PointerInnerHandle<'_, D>, event: &ButtonEvent) {
        handle.button(data, event);

        if handle.current_pressed().is_empty() {
            // the user dropped, proceed to the drop
            self.should_drop = true;
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    fn start_data(&self) -> &PointerGrabStartData<D> {
        self.pointer_start_data.as_ref().unwrap()
    }

    fn unset(&mut self, data: &mut D) {
        if self.should_drop {
            self.drop(data, DndTarget::Pointer);
        } else {
            self.cancel(data);
        }
    }
}
