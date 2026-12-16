// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The logic shared by the pointer and the touch grab

use super::*;

impl<D, S, F> DnDGrab<D, S, F>
where
    D: DndGrabHandler,
    D: SeatHandler,
    D: 'static,
    S: Source,
    F: DndFocus<D> + 'static,
{
    pub(super) fn update_focus(
        &mut self,
        data: &mut D,
        focus: Option<(F, Point<f64, Logical>)>,
        location: Point<f64, Logical>,
        serial: Serial,
        time: InputTime,
    ) {
        if self
            .current_focus
            .as_ref()
            .is_some_and(|current| focus.as_ref().is_none_or(|(f, _)| f != current))
        {
            // focus changed, we need to make a leave if appropriate
            if let Some(focus) = self.current_focus.take() {
                // only leave if there is a data source or we are on the original client
                focus.leave(data, self.offer_data.as_mut(), &self.seat);

                // disable the offers
                if let Some(offer_data) = self.offer_data.take() {
                    offer_data.disable();
                }
            }
        }

        if let Some((focus, surface_location)) = focus {
            // early return if the surface is no longer valid
            if !focus.alive() {
                return;
            }

            let (x, y) = (location - surface_location).into();
            if self.current_focus.is_none() {
                if self
                    .data_source
                    .metadata()
                    .is_some_and(|metadata| metadata.mime_types.is_empty())
                {
                    // delay until they have materialized
                    return;
                }

                // We entered a new surface, send the data offer if appropriate
                self.offer_data = focus.enter(
                    data,
                    #[cfg(feature = "wayland_frontend")]
                    &self.dh,
                    self.data_source.clone(),
                    &self.seat,
                    Point::new(x, y),
                    &serial,
                );
                self.current_focus = Some(focus);
            } else {
                // make a move
                focus.motion(data, self.offer_data.as_mut(), &self.seat, Point::new(x, y), time);
            }
        }
    }

    pub(super) fn cancel(&mut self, data: &mut D) {
        if let Some(ref offer_data) = self.offer_data {
            offer_data.disable();
        }

        self.data_source.cancel();

        DndGrabHandler::cancelled(data, self.seat.clone(), self.last_position);

        if let Some(ref focus) = self.current_focus {
            focus.leave(data, self.offer_data.as_mut(), &self.seat);
        }
    }

    pub(super) fn drop<'a>(&'a mut self, data: &mut D, into_target: impl Fn(&'a F) -> DndTarget<'a, D>) {
        // the user dropped, proceed to the drop
        let validated = self.offer_data.as_ref().is_some_and(|data| data.validated());
        if let Some(ref focus) = self.current_focus {
            focus.drop(data, self.offer_data.as_mut(), &self.seat);
        }

        if let Some(ref offer_data) = self.offer_data {
            if validated {
                offer_data.drop();
            } else {
                offer_data.disable();
            }
        }

        if !validated {
            self.data_source.cancel();
        } else {
            self.data_source.drop_performed();
        }

        DndGrabHandler::dropped(
            data,
            self.current_focus.as_ref().map(into_target),
            validated,
            self.seat.clone(),
            self.last_position,
        );
        // in all cases abandon the drop
        // no more buttons are pressed, release the grab
        if let Some(ref focus) = self.current_focus {
            focus.leave(data, self.offer_data.as_mut(), &self.seat);
        }
    }
}
