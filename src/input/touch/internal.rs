// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The internal state of the touch points and their grabs

use super::*;

pub(crate) struct TouchInternal<D: SeatHandler> {
    pub(crate) focus: HashMap<TouchSlot, TouchSlotState<D>>,
    pub(super) pending_frame: Option<FrameMarker>,
    pub(super) default_grab: Box<dyn Fn() -> Box<dyn TouchGrab<D>> + Send + 'static>,
}

impl<D: SeatHandler> Drop for TouchInternal<D> {
    fn drop(&mut self) {
        if let Some(marker) = self.pending_frame.take() {
            frame_marker::remove(marker.0);
        }
    }
}

pub(crate) struct TouchSlotState<D: SeatHandler> {
    pub(crate) focus: Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)>,
    pub(super) frame_pending: Option<<D as SeatHandler>::TouchFocus>,
    pub(crate) location: Point<f64, Logical>,
    pub(super) pending: FrameMarker,
    pub(super) current: Option<FrameMarker>,
}

impl<D: SeatHandler> fmt::Debug for TouchSlotState<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TouchSlotState")
            .field("focus", &self.focus)
            .field("frame_pending", &self.frame_pending)
            .field("location", &self.location)
            .field("pending", &self.pending)
            .field("current", &self.current)
            .finish()
    }
}

// image_callback does not implement debug, so we have to impl Debug manually
impl<D: SeatHandler> fmt::Debug for TouchInternal<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TouchInternal")
            .field("focus", &self.focus)
            .finish()
    }
}

impl<D: SeatHandler + 'static> TouchInternal<D> {
    pub(super) fn new<F>(default_grab: F) -> Self
    where
        F: Fn() -> Box<dyn TouchGrab<D>> + Send + 'static,
    {
        Self {
            focus: Default::default(),
            pending_frame: None,
            default_grab: Box::new(default_grab),
        }
    }

    pub(super) fn down(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        focus: Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)>,
        event: &DownEvent,
    ) {
        let marker = self.frame_marker();
        self.focus
            .entry(event.slot)
            .and_modify(|state| {
                state.pending = marker;
                state.frame_pending = None;
                state.location = event.location;
                state.focus.clone_from(&focus);
            })
            .or_insert_with(|| TouchSlotState {
                focus,
                frame_pending: None,
                location: event.location,
                pending: marker,
                current: None,
            });

        let state = self.focus.get(&event.slot).unwrap();
        if let Some((focus, loc)) = state.focus.as_ref() {
            let mut new_event = event.clone();
            new_event.location -= *loc;
            focus.down(seat, data, &new_event);
        }
    }

    pub(super) fn up(&mut self, data: &mut D, seat: &Seat<D>, event: &UpEvent) {
        let marker = self.frame_marker();
        let Some(state) = self.focus.get_mut(&event.slot) else {
            return;
        };
        state.pending = marker;
        if let Some((focus, _)) = state.focus.take() {
            focus.up(seat, data, event);

            // Keep the focus around to be able to send a frame event after up, but move
            // it out of the current focus to prevent sending other events.
            state.frame_pending = Some(focus);
        }
    }

    pub(super) fn motion(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        _focus: Option<(<D as SeatHandler>::TouchFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        let marker = self.frame_marker();
        let Some(state) = self.focus.get_mut(&event.slot) else {
            return;
        };
        state.pending = marker;
        state.location = event.location;
        if let Some((focus, loc)) = state.focus.as_ref() {
            let mut new_event = event.clone();
            new_event.location -= *loc;
            focus.motion(seat, data, &new_event);
        }
    }

    pub(super) fn frame(&mut self, data: &mut D, seat: &Seat<D>) {
        let Some(marker) = self.pending_frame.take() else {
            tracing::warn!("frame called without prior events");
            return;
        };

        for state in self.focus.values_mut() {
            if state.current.map(|c| c == state.pending).unwrap_or(false) {
                continue;
            }
            state.current = Some(marker);

            // Send the frame event for any stored focus in the up handler
            if let Some(focus) = state.frame_pending.take() {
                if focus.last_frame(seat, data) != Some(marker) {
                    focus.frame(seat, data, marker);
                }
            }

            if let Some((focus, _)) = state.focus.as_ref() {
                if focus.last_frame(seat, data) != Some(marker) {
                    focus.frame(seat, data, marker);
                }
            }
        }

        frame_marker::remove(marker.0);
    }

    pub(super) fn cancel(&mut self, data: &mut D, seat: &Seat<D>) {
        let Some(marker) = self.pending_frame.take() else {
            tracing::warn!("cancel called without prior events");
            return;
        };

        for state in self.focus.values_mut() {
            if state.current.map(|c| c == state.pending).unwrap_or(false) {
                continue;
            }

            state.current = Some(marker);

            if let Some((focus, _)) = state.focus.take() {
                if focus.last_frame(seat, data) != Some(marker) {
                    focus.cancel(seat, data, marker);
                }
            }
        }

        frame_marker::remove(marker.0);
    }

    pub(super) fn shape(&mut self, data: &mut D, seat: &Seat<D>, event: &ShapeEvent) {
        let marker = self.frame_marker();

        let Some(state) = self.focus.get_mut(&event.slot) else {
            return;
        };

        state.pending = marker;
        if let Some((focus, _)) = state.focus.as_ref() {
            focus.shape(seat, data, event);
        }
    }

    pub(super) fn orientation(&mut self, data: &mut D, seat: &Seat<D>, event: &OrientationEvent) {
        let marker = self.frame_marker();

        let Some(state) = self.focus.get_mut(&event.slot) else {
            return;
        };
        state.pending = marker;
        if let Some((focus, _)) = state.focus.as_ref() {
            focus.orientation(seat, data, event);
        }
    }

    pub(super) fn frame_marker(&mut self) -> FrameMarker {
        *self
            .pending_frame
            .get_or_insert_with(|| FrameMarker(frame_marker::next()))
    }
}
