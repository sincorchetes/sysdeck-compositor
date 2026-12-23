// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The gestures of the touchpad and what the window does with the others (see `tests`)

use super::tests::{SIZE, inner, one, run};
use super::*;
use crate::backend::input::{GestureEndEvent, GesturePinchUpdateEvent};
use winit::event::TouchPhase;

#[test]
fn a_hold_begins_ends_or_is_cancelled_and_its_movement_says_nothing() {
    let hold = |phase| {
        one(WindowEvent::HoldGesture {
            device_id: None,
            phase,
        })
    };

    assert!(matches!(
        hold(TouchPhase::Started).as_slice(),
        [WinitEvent::Input(InputEvent::GestureHoldBegin { .. })]
    ));
    assert!(hold(TouchPhase::Moved).is_empty());
    let ended = hold(TouchPhase::Ended);
    let [WinitEvent::Input(InputEvent::GestureHoldEnd { event })] = ended.as_slice() else {
        panic!("{ended:?}");
    };
    assert!(!event.cancelled());
    let cancelled = hold(TouchPhase::Cancelled);
    let [WinitEvent::Input(InputEvent::GestureHoldEnd { event })] = cancelled.as_slice() else {
        panic!("{cancelled:?}");
    };
    assert!(event.cancelled());
}

#[test]
fn a_pinch_goes_from_its_begin_through_updates_with_scale_rotation_and_pan_to_its_end() {
    let mut inner = inner();
    inner.scale_factor = 2.0;
    let pinch = |delta, phase| WindowEvent::PinchGesture {
        device_id: None,
        delta,
        phase,
    };

    let events = run(
        &mut inner,
        SIZE,
        vec![
            pinch(0.0, TouchPhase::Started),
            WindowEvent::RotationGesture {
                device_id: None,
                delta: 10.0,
                phase: TouchPhase::Moved,
            },
            WindowEvent::PanGesture {
                device_id: None,
                delta: PhysicalPosition::new(8.0, 4.0),
                phase: TouchPhase::Moved,
            },
            pinch(0.5, TouchPhase::Moved),
            pinch(0.25, TouchPhase::Moved),
            pinch(0.0, TouchPhase::Ended),
            pinch(0.0, TouchPhase::Cancelled),
        ],
    );

    let [
        WinitEvent::Input(InputEvent::GesturePinchBegin { .. }),
        WinitEvent::Input(InputEvent::GesturePinchUpdate { event: first }),
        WinitEvent::Input(InputEvent::GesturePinchUpdate { event: second }),
        WinitEvent::Input(InputEvent::GesturePinchEnd { event: ended }),
        WinitEvent::Input(InputEvent::GesturePinchEnd { event: cancelled }),
    ] = events.as_slice()
    else {
        panic!("{events:?}");
    };
    assert_eq!(first.scale(), 1.5);
    assert_eq!(first.rotation(), -10.0);
    assert_eq!(
        (first.delta_x(), first.delta_y()),
        (4.0, 2.0),
        "the pan is in logical pixels"
    );
    assert_eq!(second.scale(), 1.75);
    assert_eq!(
        (second.rotation(), second.delta_x(), second.delta_y()),
        (0.0, 0.0, 0.0)
    );
    assert!(!ended.cancelled());
    assert!(cancelled.cancelled());
}

#[test]
fn a_rotation_or_pan_that_starts_ends_or_is_cancelled_drops_what_was_pending() {
    for phase in [TouchPhase::Started, TouchPhase::Ended, TouchPhase::Cancelled] {
        let mut inner = inner();
        inner.pinch_gesture_state.push_rotation(5.0);
        inner.pinch_gesture_state.push_pan((3.0, 3.0).into());

        let events = run(
            &mut inner,
            SIZE,
            vec![
                WindowEvent::RotationGesture {
                    device_id: None,
                    delta: 99.0,
                    phase,
                },
                WindowEvent::PanGesture {
                    device_id: None,
                    delta: PhysicalPosition::new(99.0, 99.0),
                    phase,
                },
            ],
        );

        assert!(events.is_empty());
        assert_eq!(inner.pinch_gesture_state.rotation, 0.0, "{phase:?}");
        assert_eq!(inner.pinch_gesture_state.pan.x, 0.0, "{phase:?}");
    }
}

#[test]
fn a_new_pinch_starts_from_one() {
    let mut inner = inner();
    inner.pinch_gesture_state.push_scale(3.0);

    run(
        &mut inner,
        SIZE,
        vec![WindowEvent::PinchGesture {
            device_id: None,
            delta: 0.0,
            phase: TouchPhase::Started,
        }],
    );

    assert_eq!(inner.pinch_gesture_state.scale, 1.0);
}
