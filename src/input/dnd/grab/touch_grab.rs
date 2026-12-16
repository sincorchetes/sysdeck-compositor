// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The touch grab of a drag and drop and its finishing

use super::*;

impl<D, S> TouchGrab<D> for DnDGrab<D, S, D::TouchFocus>
where
    D: DndGrabHandler,
    D: SeatHandler,
    <D as SeatHandler>::TouchFocus: DndFocus<D> + 'static,
    D: 'static,
    S: Source,
{
    fn down(
        &mut self,
        _data: &mut D,
        _handle: &mut TouchInnerHandle<'_, D>,
        _focus: Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)>,
        _event: &DownEvent,
    ) {
        // Ignore
    }

    fn up(&mut self, data: &mut D, handle: &mut TouchInnerHandle<'_, D>, event: &UpEvent) {
        if event.slot != self.start_data().slot {
            return;
        }

        // the user dropped, proceed to the drop
        self.should_drop = true;
        handle.unset_grab(self, data);
    }

    fn motion(
        &mut self,
        data: &mut D,
        handle: &mut TouchInnerHandle<'_, D>,
        focus: Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)>,
        event: &TouchMotionEvent,
    ) {
        if event.slot != self.start_data().slot {
            return;
        }

        handle.motion(data, self.touch_focus(), event);

        self.last_position = event.location;

        self.update_focus(
            data,
            focus,
            event.location,
            SERIAL_COUNTER.next_serial(),
            event.time,
        );
    }

    fn frame(&mut self, data: &mut D, handle: &mut TouchInnerHandle<'_, D>) {
        handle.frame(data);
    }

    fn cancel(&mut self, data: &mut D, handle: &mut TouchInnerHandle<'_, D>) {
        handle.unset_grab(self, data);
    }

    fn shape(
        &mut self,
        _data: &mut D,
        _handle: &mut TouchInnerHandle<'_, D>,
        _event: &crate::input::touch::ShapeEvent,
    ) {
    }

    fn orientation(
        &mut self,
        _data: &mut D,
        _handle: &mut TouchInnerHandle<'_, D>,
        _event: &crate::input::touch::OrientationEvent,
    ) {
    }

    fn start_data(&self) -> &TouchGrabStartData<D> {
        self.touch_start_data.as_ref().unwrap()
    }

    fn unset(&mut self, data: &mut D) {
        if self.should_drop {
            self.drop(data, DndTarget::Touch);
        } else {
            self.cancel(data);
        }
    }
}

impl<D, S> DnDGrab<D, S, D::PointerFocus>
where
    D: DndGrabHandler,
    D: SeatHandler,
    <D as SeatHandler>::PointerFocus: DndFocus<D> + 'static,
    D: 'static,
    S: Source,
{
    pub(super) fn ptr_focus(&self) -> Option<(<D as SeatHandler>::PointerFocus, Point<f64, Logical>)> {
        None
    }
}

impl<D, S> DnDGrab<D, S, D::TouchFocus>
where
    D: DndGrabHandler,
    D: SeatHandler,
    <D as SeatHandler>::TouchFocus: DndFocus<D> + 'static,
    D: 'static,
    S: Source,
{
    pub(super) fn touch_focus(&self) -> Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)> {
        None
    }
}
