// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The grabs of a tool: the one the tip starts, and those of a compositor, held, ended and handed over

use std::sync::{Arc, Mutex};

use wayland_server::protocol::wl_surface::WlSurface;

use super::{
    tool_events::{BUTTON, DOWN, FRAME, PRESSURE, PROXIMITY_IN, PROXIMITY_OUT, STYLUS, UP, opcodes},
    *,
};
use crate::{
    backend::input::InputTime,
    input::{
        pointer::Focus,
        tablet::tool::{
            AxisFrame, ButtonEvent, DownEvent, DownGrab, GrabStartData, GrabTrigger, MotionEvent,
            ProximityOutEvent, TabletToolGrab, TabletToolInnerHandle, UpEvent,
        },
    },
    utils::{Logical, Point, Serial},
    wayland::fuzz::FuzzState,
};

type Log = Arc<Mutex<Vec<String>>>;

#[derive(Clone, Copy, PartialEq)]
enum OnButton {
    Nothing,
    EndAndRestoreFocus,
    HandOverToAnother,
}

struct TestGrab {
    start: GrabStartData<FuzzState>,
    log: Log,
    name: &'static str,
    on_button: OnButton,
    next: Option<Log>,
}

impl TestGrab {
    fn new(log: &Log) -> Self {
        Self::on(log, None)
    }

    fn on(log: &Log, focus: Option<WlSurface>) -> Self {
        Self {
            start: GrabStartData {
                focus: focus.map(|surface| (surface, (0.0, 0.0).into())),
                trigger: GrabTrigger::Proximity,
                location: (0.0, 0.0).into(),
            },
            log: log.clone(),
            name: "grab",
            on_button: OnButton::Nothing,
            next: None,
        }
    }

    fn note(&self, what: impl Into<String>) {
        self.log
            .lock()
            .unwrap()
            .push(format!("{}: {}", self.name, what.into()));
    }
}

impl TabletToolGrab<FuzzState> for TestGrab {
    fn start_data(&self) -> &GrabStartData<FuzzState> {
        &self.start
    }

    fn proximity_out(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TabletToolInnerHandle<'_, FuzzState>,
        event: &ProximityOutEvent,
    ) {
        handle.proximity_out(data, event);
    }

    fn motion(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TabletToolInnerHandle<'_, FuzzState>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, focus, event);
    }

    fn down(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TabletToolInnerHandle<'_, FuzzState>,
        event: &DownEvent,
    ) {
        handle.down(data, event);
    }

    fn up(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TabletToolInnerHandle<'_, FuzzState>,
        event: &UpEvent,
    ) {
        handle.up(data, event);
    }

    fn button(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TabletToolInnerHandle<'_, FuzzState>,
        event: &ButtonEvent,
    ) {
        self.note("button");
        self.note(format!("focus={}", handle.current_focus().is_some()));
        let location = handle.current_location();
        self.note(format!("location=({}, {})", location.x, location.y));
        self.note(format!("pressed={:?}", handle.current_pressed()));
        self.note(format!("tablet={}", handle.current_tablet().descriptor().name));
        self.note(format!(
            "handle={}",
            format!("{handle:?}").starts_with("TabletToolInnerHandle")
        ));
        handle.button(data, event);
        match self.on_button {
            OnButton::Nothing => {}
            OnButton::EndAndRestoreFocus => {
                handle.unset_grab(self, data, event.serial, event.time, true);
            }
            OnButton::HandOverToAnother => {
                let mut next = TestGrab::new(self.next.as_ref().unwrap());
                next.name = "next";
                handle.set_grab(self, data, event.time, event.serial, Focus::Keep, next);
            }
        }
    }

    fn axis(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TabletToolInnerHandle<'_, FuzzState>,
        frame: AxisFrame,
    ) {
        handle.axis(data, frame);
    }

    fn frame(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TabletToolInnerHandle<'_, FuzzState>,
        time: InputTime,
    ) {
        handle.frame(data, time);
    }

    fn unset(&mut self, _data: &mut FuzzState) {
        self.note("unset");
    }
}

fn log() -> Log {
    Arc::new(Mutex::new(Vec::new()))
}

fn entries(log: &Log) -> Vec<String> {
    log.lock().unwrap().clone()
}

fn grab(drawing: &mut Drawing, grab: TestGrab, serial: u32, focus: Focus) {
    drawing.desk.client.with_tool(&pen(), |tool, data| {
        tool.set_grab(data, grab, InputTime::from_millis(1), Serial::from(serial), focus);
    });
}

fn grabbed(drawing: &mut Drawing) -> bool {
    drawing.desk.client.with_tool(&pen(), |tool, _| tool.is_grabbed())
}

mod down;
mod held;
mod inner;
