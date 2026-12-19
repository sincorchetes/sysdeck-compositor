// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A grab of the pointer of a compositor: what it sees of the pointer, and how it ends or hands over

use std::sync::{Arc, Mutex as StdMutex};

use wayland_server::protocol::wl_surface::WlSurface;

use super::*;
use crate::input::pointer::{
    GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent,
    GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent,
    RelativeMotionEvent,
};

type Log = Arc<StdMutex<Vec<String>>>;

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
                button: 0x110,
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

macro_rules! pass_gestures {
    ($($name:ident: $event:ty),* $(,)?) => {
        $(
            fn $name(&mut self, data: &mut FuzzState, handle: &mut PointerInnerHandle<'_, FuzzState>, event: &$event) {
                crate::input::pointer::DefaultGrab.$name(data, handle, event);
            }
        )*
    };
}

impl PointerGrab<FuzzState> for TestGrab {
    fn motion(
        &mut self,
        data: &mut FuzzState,
        handle: &mut PointerInnerHandle<'_, FuzzState>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, focus, event);
    }

    fn relative_motion(
        &mut self,
        data: &mut FuzzState,
        handle: &mut PointerInnerHandle<'_, FuzzState>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(
        &mut self,
        data: &mut FuzzState,
        handle: &mut PointerInnerHandle<'_, FuzzState>,
        event: &ButtonEvent,
    ) {
        self.note("button");
        self.note(format!("focus={}", handle.current_focus().is_some()));
        let location = handle.current_location();
        self.note(format!("location=({}, {})", location.x, location.y));
        self.note(format!("pressed={:?}", handle.current_pressed()));
        self.note(format!(
            "handle={}",
            format!("{handle:?}").starts_with("PointerInnerHandle")
        ));
        match self.on_button {
            OnButton::Nothing => {}
            OnButton::EndAndRestoreFocus => {
                handle.unset_grab(self, data, event.serial, event.time, true);
            }
            OnButton::HandOverToAnother => {
                let mut next = TestGrab::new(self.next.as_ref().unwrap());
                next.name = "next";
                handle.set_grab(self, data, event.serial, Focus::Keep, next);
            }
        }
    }

    fn axis(
        &mut self,
        data: &mut FuzzState,
        handle: &mut PointerInnerHandle<'_, FuzzState>,
        details: AxisFrame,
    ) {
        handle.axis(data, details);
    }

    fn frame(&mut self, data: &mut FuzzState, handle: &mut PointerInnerHandle<'_, FuzzState>) {
        handle.frame(data);
    }

    pass_gestures! {
        gesture_swipe_begin: GestureSwipeBeginEvent,
        gesture_swipe_update: GestureSwipeUpdateEvent,
        gesture_swipe_end: GestureSwipeEndEvent,
        gesture_pinch_begin: GesturePinchBeginEvent,
        gesture_pinch_update: GesturePinchUpdateEvent,
        gesture_pinch_end: GesturePinchEndEvent,
        gesture_hold_begin: GestureHoldBeginEvent,
        gesture_hold_end: GestureHoldEndEvent,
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

fn grab(pointing: &mut Pointing, grab: TestGrab, serial: u32, focus: Focus) {
    pointing.with(|pointer, data| pointer.set_grab(data, grab, Serial::from(serial), focus));
}

fn over_the_surface() -> Pointing {
    let mut pointing = Pointing::new();
    pointing.client.pointer_moves(pointing.surface, 5.0, 6.0);
    pointing.events();
    pointing
}

#[test]
fn a_grab_sees_the_focus_the_location_and_the_buttons_and_its_handle_can_be_printed() {
    let mut pointing = over_the_surface();
    let log = log();
    grab(&mut pointing, TestGrab::new(&log), 3, Focus::Keep);

    pointing.button(0x111, true, 4);

    assert_eq!(
        entries(&log),
        [
            "grab: button",
            "grab: focus=true",
            "grab: location=(5, 6)",
            "grab: pressed=[273]",
            "grab: handle=true"
        ]
    );
}

#[test]
fn a_grab_that_keeps_the_focus_tells_the_client_nothing_and_one_that_clears_it_makes_it_leave() {
    let mut pointing = over_the_surface();
    let log = log();

    grab(&mut pointing, TestGrab::new(&log), 3, Focus::Keep);
    assert_eq!(pointing.events(), vec![]);

    grab(&mut pointing, TestGrab::new(&log), 4, Focus::Clear);
    assert_eq!(opcodes(&pointing.events()), [LEAVE, FRAME]);
    assert!(pointing.with(|pointer, _| pointer.current_focus()).is_none());
}

#[test]
fn ending_a_grab_tells_it_once_gives_the_focus_back_and_a_new_grab_ends_the_old_one() {
    let mut pointing = over_the_surface();
    let (first, second) = (log(), log());
    grab(&mut pointing, TestGrab::new(&first), 1, Focus::Clear);
    pointing.events();

    grab(&mut pointing, TestGrab::new(&second), 2, Focus::Keep);
    assert_eq!(entries(&first), ["grab: unset"]);

    pointing.with(|pointer, data| pointer.unset_grab(data, Serial::from(3), InputTime::from_millis(1)));
    pointing.with(|pointer, data| pointer.unset_grab(data, Serial::from(4), InputTime::from_millis(1)));

    assert!(!pointing.with(|pointer, _| pointer.is_grabbed()));
    assert_eq!(entries(&second), ["grab: unset"]);
    assert!(
        opcodes(&pointing.events()).contains(&ENTER),
        "the focus came back"
    );
}

#[test]
fn a_grab_can_end_itself_and_give_the_focus_back() {
    let mut pointing = over_the_surface();
    let log = log();
    let mut ending = TestGrab::new(&log);
    ending.on_button = OnButton::EndAndRestoreFocus;
    grab(&mut pointing, ending, 1, Focus::Clear);
    pointing.events();

    pointing.button(0x110, true, 2);

    assert!(!pointing.with(|pointer, _| pointer.is_grabbed()));
    assert!(opcodes(&pointing.events()).contains(&ENTER));
}

#[test]
fn a_grab_can_hand_the_pointer_over_to_another() {
    let mut pointing = over_the_surface();
    let (first, second) = (log(), log());
    let mut handing = TestGrab::new(&first);
    handing.on_button = OnButton::HandOverToAnother;
    handing.next = Some(second.clone());
    grab(&mut pointing, handing, 1, Focus::Keep);

    pointing.button(0x110, true, 2);
    pointing.button(0x110, false, 3);

    assert!(entries(&first).contains(&"grab: unset".to_owned()));
    assert!(entries(&second).contains(&"next: button".to_owned()));
}

#[test]
fn a_grab_of_a_surface_that_is_gone_ends_with_the_next_event() {
    let mut pointing = over_the_surface();
    let log = log();
    let surface = pointing.client.resource::<WlSurface>(pointing.surface);
    grab(&mut pointing, TestGrab::on(&log, Some(surface)), 1, Focus::Keep);
    pointing.button(0x110, true, 2);
    assert!(
        pointing.with(|pointer, _| pointer.is_grabbed()),
        "its surface is alive"
    );
    log.lock().unwrap().clear();

    pointing.client.send(pointing.surface, 0, &[]);
    pointing.button(0x110, false, 3);

    assert!(!pointing.with(|pointer, _| pointer.is_grabbed()));
    assert_eq!(entries(&log), ["grab: unset"]);
}
