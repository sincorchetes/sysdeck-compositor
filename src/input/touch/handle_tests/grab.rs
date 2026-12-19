// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A grab of the touch of a compositor: how it is held, replaced, ended and handed over

use std::sync::{Arc, Mutex as StdMutex};

use wayland_server::protocol::wl_surface::WlSurface;

use super::*;

type Log = Arc<StdMutex<Vec<String>>>;

#[derive(Clone, Copy, PartialEq)]
enum OnDown {
    Nothing,
    End,
    HandOverToAnother,
}

struct TestGrab {
    start: GrabStartData<FuzzState>,
    log: Log,
    name: &'static str,
    on_down: OnDown,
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
                slot: TouchSlot::from(Some(0)),
                location: (0.0, 0.0).into(),
            },
            log: log.clone(),
            name: "grab",
            on_down: OnDown::Nothing,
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

impl TouchGrab<FuzzState> for TestGrab {
    fn down(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TouchInnerHandle<'_, FuzzState>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &DownEvent,
    ) {
        self.note("down");
        self.note(format!(
            "handle={}",
            format!("{handle:?}").starts_with("TouchInnerHandle")
        ));
        handle.down(data, focus, event);
        match self.on_down {
            OnDown::Nothing => {}
            OnDown::End => handle.unset_grab(self, data),
            OnDown::HandOverToAnother => {
                let mut next = TestGrab::new(self.next.as_ref().unwrap());
                next.name = "next";
                handle.set_grab(self, data, event.serial, next);
            }
        }
    }

    fn up(&mut self, data: &mut FuzzState, handle: &mut TouchInnerHandle<'_, FuzzState>, event: &UpEvent) {
        handle.up(data, event);
    }

    fn motion(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TouchInnerHandle<'_, FuzzState>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, focus, event);
    }

    fn frame(&mut self, data: &mut FuzzState, handle: &mut TouchInnerHandle<'_, FuzzState>) {
        handle.frame(data);
    }

    fn cancel(&mut self, data: &mut FuzzState, handle: &mut TouchInnerHandle<'_, FuzzState>) {
        handle.cancel(data);
    }

    fn shape(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TouchInnerHandle<'_, FuzzState>,
        event: &ShapeEvent,
    ) {
        handle.shape(data, event);
    }

    fn orientation(
        &mut self,
        data: &mut FuzzState,
        handle: &mut TouchInnerHandle<'_, FuzzState>,
        event: &OrientationEvent,
    ) {
        handle.orientation(data, event);
    }

    fn start_data(&self) -> &GrabStartData<FuzzState> {
        &self.start
    }

    fn unset(&mut self, _data: &mut FuzzState) {
        self.note("unset");
    }
}

fn log() -> Log {
    Arc::new(StdMutex::new(Vec::new()))
}

fn entries(log: &Log) -> Vec<String> {
    log.lock().unwrap().clone()
}

fn grab(touching: &mut Touching, grab: TestGrab, serial: u32) {
    touching.with(|touch, data| touch.set_grab(data, grab, Serial::from(serial)));
}

#[test]
fn a_touch_without_a_grab_says_so() {
    let mut touching = Touching::new();

    assert!(!touching.with(|touch, _| touch.is_grabbed()));
    assert!(!touching.with(|touch, _| touch.has_grab(Serial::from(1))));
    assert!(touching.with(|touch, _| touch.grab_start_data()).is_none());
    assert!(touching.with(|touch, _| touch.with_grab(|_, _| ())).is_none());
    assert_eq!(touching.with(|touch, _| touch.last_down()), None);
}

#[test]
fn a_grab_gets_the_events_and_ending_it_tells_it_once() {
    let mut touching = Touching::new();
    let log = log();
    grab(&mut touching, TestGrab::new(&log), 5);
    assert!(touching.with(|touch, _| touch.has_grab(Serial::from(5))));

    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 6);
    assert_eq!(entries(&log), ["grab: down", "grab: handle=true"]);
    assert_eq!(opcodes(&touching.events()), [DOWN]);

    touching.with(|touch, data| touch.unset_grab(data));
    touching.with(|touch, data| touch.unset_grab(data));
    assert!(!touching.with(|touch, _| touch.is_grabbed()));
    assert_eq!(entries(&log).last().map(String::as_str), Some("grab: unset"));
    assert_eq!(
        entries(&log).iter().filter(|line| *line == "grab: unset").count(),
        1
    );
}

#[test]
fn a_new_grab_ends_the_old_one() {
    let mut touching = Touching::new();
    let (first, second) = (log(), log());
    grab(&mut touching, TestGrab::new(&first), 1);

    grab(&mut touching, TestGrab::new(&second), 2);

    assert_eq!(entries(&first), ["grab: unset"]);
    assert!(entries(&second).is_empty());
}

#[test]
fn a_grab_can_end_itself() {
    let mut touching = Touching::new();
    let log = log();
    let mut ending = TestGrab::new(&log);
    ending.on_down = OnDown::End;
    grab(&mut touching, ending, 1);

    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 2);

    assert!(entries(&log).contains(&"grab: unset".to_owned()));
    assert!(!touching.with(|touch, _| touch.has_grab(Serial::from(1))));
}

#[test]
fn a_grab_can_hand_the_touch_over_to_another() {
    let mut touching = Touching::new();
    let (first, second) = (log(), log());
    let mut handing = TestGrab::new(&first);
    handing.on_down = OnDown::HandOverToAnother;
    handing.next = Some(second.clone());
    grab(&mut touching, handing, 1);

    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 2);
    touching.client.touch_down(touching.surface, 2, 6.0, 6.0, 3);

    assert!(entries(&first).contains(&"grab: unset".to_owned()));
    assert!(entries(&second).contains(&"next: down".to_owned()));
}

#[test]
fn a_grab_of_a_surface_that_is_gone_ends_with_the_next_event() {
    let mut touching = Touching::new();
    let log = log();
    let surface = touching.client.resource::<WlSurface>(touching.surface);
    grab(&mut touching, TestGrab::on(&log, Some(surface)), 1);
    touching.client.touch_down(touching.surface, 1, 5.0, 5.0, 2);
    assert!(
        touching.with(|touch, _| touch.has_grab(Serial::from(1))),
        "its surface is alive"
    );
    log.lock().unwrap().clear();

    touching.client.send(touching.surface, 0, &[]);
    touching.client.touch_up(1, 3);

    assert!(!touching.with(|touch, _| touch.is_grabbed()));
    assert_eq!(entries(&log), ["grab: unset"]);
}
