// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The internal state of a tool and its grabs

use super::*;

pub(crate) struct TabletToolInternal<D: TabletSeatHandler> {
    pub(crate) focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
    pub(super) pending_focus: Option<(<D as TabletSeatHandler>::ToolFocus, Point<f64, Logical>)>,
    pub(super) previous_focus: Option<<D as TabletSeatHandler>::ToolFocus>,

    pub(super) location: Option<Point<f64, Logical>>,
    pub(crate) tablet: Option<Tablet>,
    pub(super) current_buttons: Vec<u32>,
    pub(super) pressed_buttons: Vec<u32>,
    pub(super) tip_down: bool,
    pub(super) frame_pending: bool,

    pub(super) default_grab: Box<dyn Fn() -> Box<dyn TabletToolGrab<D>> + Send + 'static>,
}

impl<D: TabletSeatHandler> fmt::Debug for TabletToolInternal<D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabletToolHandle")
            .field("focus", &self.focus)
            .finish()
    }
}

impl<D: TabletSeatHandler + 'static> TabletToolInternal<D> {
    pub(crate) fn new<F>(default_grab: F) -> Self
    where
        F: Fn() -> Box<dyn TabletToolGrab<D>> + Send + 'static,
    {
        Self {
            focus: Default::default(),
            pending_focus: Default::default(),
            previous_focus: Default::default(),

            location: None,
            tablet: None,
            current_buttons: Default::default(),
            pressed_buttons: Default::default(),
            tip_down: false,
            frame_pending: false,

            default_grab: Box::new(default_grab),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn post_set_grab(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        time: InputTime,
        serial: Serial,
        focus: Focus,
    ) {
        if matches!(focus, Focus::Clear) {
            // A tool that is not in proximity has no location and no focus to clear
            let Some(location) = self.location else {
                return;
            };

            self.motion(
                data,
                seat,
                descriptor,
                None,
                &MotionEvent {
                    location,
                    serial,
                    time,
                },
            );
        }
    }

    pub(super) fn post_unset_grab(
        &mut self,
        data: &mut D,
        seat: &Seat<D>,
        descriptor: &TabletToolDescriptor,
        serial: Serial,
        time: InputTime,
        restore_focus: bool,
    ) {
        if let Some(location) = self.location {
            if restore_focus {
                let focus = self.pending_focus.clone();

                self.motion(
                    data,
                    seat,
                    descriptor,
                    focus,
                    &MotionEvent {
                        location,
                        serial,
                        time,
                    },
                );
            }
        }
    }
}
