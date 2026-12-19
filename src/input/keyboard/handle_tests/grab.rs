// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A grab takes the keys and the focus from the keyboard until it ends

use std::sync::Mutex as StdMutex;

use wayland_server::protocol::wl_surface::WlSurface;

use super::*;

type Log = Arc<StdMutex<Vec<String>>>;

/// What a grab does when it gets a key
#[derive(Clone, Copy, PartialEq)]
enum OnInput {
    Nothing,
    EndAndRestoreFocus,
    HandOverToAnother,
}

struct TestGrab {
    start: GrabStartData<FuzzState>,
    log: Log,
    name: &'static str,
    on_input: OnInput,
    next: Option<Log>,
}

impl TestGrab {
    fn new(log: &Log) -> Self {
        Self::on(log, None)
    }

    fn on(log: &Log, focus: Option<WlSurface>) -> Self {
        Self {
            start: GrabStartData { focus },
            log: log.clone(),
            name: "grab",
            on_input: OnInput::Nothing,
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

impl KeyboardGrab<FuzzState> for TestGrab {
    fn input(
        &mut self,
        data: &mut FuzzState,
        handle: &mut KeyboardInnerHandle<'_, FuzzState>,
        _keycode: Keycode,
        _state: KeyState,
        _modifiers: Option<ModifiersState>,
        serial: Serial,
        _time: InputTime,
    ) {
        self.note("input");
        self.note(format!("focus={}", handle.current_focus().is_some()));
        self.note(format!("shift={}", handle.modifier_state().shift));
        self.note(format!(
            "handle={}",
            format!("{handle:?}").starts_with("KeyboardInnerHandle")
        ));
        match self.on_input {
            OnInput::Nothing => {}
            OnInput::EndAndRestoreFocus => handle.unset_grab(self, data, serial, true),
            OnInput::HandOverToAnother => {
                let mut next = TestGrab::new(self.next.as_ref().unwrap());
                next.name = "next";
                handle.set_grab(self, data, serial, next);
            }
        }
    }

    fn set_focus(
        &mut self,
        _data: &mut FuzzState,
        _handle: &mut KeyboardInnerHandle<'_, FuzzState>,
        _focus: Option<WlSurface>,
        _serial: Serial,
    ) {
        self.note("set_focus");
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

fn grab(typing: &mut Typing, grab: TestGrab, serial: u32) {
    typing.with(|keyboard, state| keyboard.set_grab(state, grab, Serial::from(serial)));
}

#[test]
fn a_keyboard_without_a_grab_says_so() {
    let mut typing = Typing::new();

    assert!(!typing.with(|keyboard, _| keyboard.is_grabbed()));
    assert!(!typing.with(|keyboard, _| keyboard.has_grab(Serial::from(5))));
    assert!(typing.with(|keyboard, _| keyboard.grab_start_data()).is_none());
    assert!(typing.with(|keyboard, _| keyboard.with_grab(|_, _| ())).is_none());
}

#[test]
fn a_grab_is_known_by_its_serial_and_its_start_data() {
    let mut typing = Typing::new();
    let log = log();

    grab(&mut typing, TestGrab::new(&log), 5);

    assert!(typing.with(|keyboard, _| keyboard.is_grabbed()));
    assert!(typing.with(|keyboard, _| keyboard.has_grab(Serial::from(5))));
    assert!(!typing.with(|keyboard, _| keyboard.has_grab(Serial::from(6))));
    assert!(
        typing
            .with(|keyboard, _| keyboard.grab_start_data())
            .unwrap()
            .focus
            .is_none()
    );
    let serial = typing.with(|keyboard, _| keyboard.with_grab(|serial, _| serial));
    assert_eq!(serial, Some(Serial::from(5)));
}

#[test]
fn ending_a_grab_tells_it_once_and_a_new_grab_ends_the_old_one() {
    let mut typing = Typing::new();
    let (first, second) = (log(), log());
    grab(&mut typing, TestGrab::new(&first), 1);

    grab(&mut typing, TestGrab::new(&second), 2);
    assert_eq!(entries(&first), ["grab: unset"]);
    assert!(entries(&second).is_empty());

    typing.with(|keyboard, state| keyboard.unset_grab(state));
    typing.with(|keyboard, state| keyboard.unset_grab(state));
    assert!(!typing.with(|keyboard, _| keyboard.is_grabbed()));
    assert_eq!(entries(&second), ["grab: unset"]);
}

#[test]
fn a_key_goes_to_the_grab_and_not_to_the_client() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();
    let log = log();
    grab(&mut typing, TestGrab::new(&log), 1);
    typing.with(|keyboard, _| {
        keyboard.set_modifier_state(ModifiersState {
            shift: true,
            ..Default::default()
        })
    });

    typing.press(KEY_A, 2);

    assert_eq!(
        entries(&log),
        [
            "grab: input",
            "grab: focus=true",
            "grab: shift=true",
            "grab: handle=true"
        ]
    );
    assert_eq!(typing.events(), vec![]);
}

#[test]
fn a_key_that_bypasses_the_grab_reaches_the_client() {
    let mut typing = Typing::new();
    typing.focus();
    typing.events();
    let log = log();
    grab(&mut typing, TestGrab::new(&log), 1);

    typing.with(|keyboard, state| {
        keyboard.input_forward_bypassing_grab(
            state,
            Keycode::new(KEY_A),
            KeyState::Pressed,
            Serial::from(3),
            InputTime::from_millis(7),
            false,
        );
    });

    assert!(entries(&log).is_empty());
    assert_eq!(typing.events(), vec![(KEY, vec![3, 7, EVDEV_A, 1])]);
}

#[test]
fn a_focus_change_goes_to_the_grab_and_leaves_the_focus_where_it_was() {
    let mut typing = Typing::new();
    let log = log();
    grab(&mut typing, TestGrab::new(&log), 1);

    typing.focus();

    assert_eq!(entries(&log), ["grab: set_focus"]);
    assert!(!typing.with(|keyboard, _| keyboard.is_focused()));
}

#[test]
fn a_grab_of_a_surface_that_is_gone_ends_with_the_next_key() {
    let mut typing = Typing::new();
    let log = log();
    let surface = typing.client.resource::<WlSurface>(typing.surface);
    grab(&mut typing, TestGrab::on(&log, Some(surface)), 1);
    typing.press(KEY_A, 2);
    assert!(
        typing.with(|keyboard, _| keyboard.is_grabbed()),
        "its surface is alive"
    );
    assert_eq!(entries(&log).first().map(String::as_str), Some("grab: input"));
    log.lock().unwrap().clear();

    typing.client.send(typing.surface, 0, &[]);
    typing.press(KEY_A + 1, 3);

    assert!(!typing.with(|keyboard, _| keyboard.is_grabbed()));
    assert_eq!(entries(&log), ["grab: unset"]);
}

#[test]
fn a_grab_can_end_itself_and_give_the_focus_back() {
    let mut typing = Typing::new();
    typing.focus();
    let log = log();
    let mut ending = TestGrab::new(&log);
    ending.on_input = OnInput::EndAndRestoreFocus;
    grab(&mut typing, ending, 1);
    typing.client.keyboard_focus(None);
    typing.events();

    typing.press(KEY_A, 2);

    assert!(!typing.with(|keyboard, _| keyboard.is_grabbed()));
    assert!(entries(&log).contains(&"grab: unset".to_owned()));
    assert!(
        !typing.with(|keyboard, _| keyboard.is_focused()),
        "the focus asked for was none"
    );
}

#[test]
fn a_grab_can_hand_the_keyboard_over_to_another() {
    let mut typing = Typing::new();
    let (first, second) = (log(), log());
    let mut handing = TestGrab::new(&first);
    handing.on_input = OnInput::HandOverToAnother;
    handing.next = Some(second.clone());
    grab(&mut typing, handing, 1);

    typing.press(KEY_A, 2);
    typing.press(KEY_A + 1, 3);

    assert!(entries(&first).contains(&"grab: unset".to_owned()));
    assert!(entries(&second).contains(&"next: input".to_owned()));
}

#[test]
fn the_start_data_of_a_grab_can_be_printed() {
    let mut typing = Typing::new();
    let log = log();
    let surface = typing.client.resource::<WlSurface>(typing.surface);
    grab(&mut typing, TestGrab::on(&log, Some(surface)), 1);

    let text = typing.with(|keyboard, _| format!("{:?}", keyboard.grab_start_data().unwrap()));

    assert!(text.starts_with("GrabStartData"), "{text}");
}
