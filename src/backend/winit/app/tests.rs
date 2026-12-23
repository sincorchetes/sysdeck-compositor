// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use crate::backend::input::{
    AbsolutePositionEvent, Axis, AxisSource, ButtonState, PointerAxisEvent, PointerButtonEvent, TouchEvent,
    TouchSlot,
};
use winit::event::{FingerId, MouseButton, MouseScrollDelta, ScrollSource};

pub(super) const SIZE: PhysicalSize<u32> = PhysicalSize::new(200, 100);

pub(super) fn inner() -> WinitEventLoopInner {
    WinitEventLoopInner {
        window_attributes: WindowAttributes::default(),
        window: None,
        window_create_error: None,
        key_counter: 0,
        scale_factor: 1.0,
        pinch_gesture_state: Default::default(),
    }
}

pub(super) fn run(
    inner: &mut WinitEventLoopInner,
    size: PhysicalSize<u32>,
    events: Vec<WindowEvent>,
) -> Vec<WinitEvent> {
    let mut seen = Vec::new();
    let mut app = WinitEventLoopApp {
        inner,
        callback: |event| seen.push(event),
    };
    for event in events {
        app.handle_window_event(size, event);
    }
    seen
}

pub(super) fn one(event: WindowEvent) -> Vec<WinitEvent> {
    run(&mut inner(), SIZE, vec![event])
}

fn finger() -> FingerId {
    FingerId::from_raw(7)
}

#[test]
fn a_position_is_a_fraction_of_the_size_and_a_size_of_zero_does_not_divide_by_it() {
    let at = |x, y, w, h| relative_position(PhysicalPosition::new(x, y), PhysicalSize::new(w, h));

    assert_eq!(at(50.0, 25.0, 200, 100), RelativePosition::new(0.25, 0.25));
    assert_eq!(at(50.0, 10.0, 200, 100), RelativePosition::new(0.25, 0.1));
    assert_eq!(at(5.0, 7.0, 0, 0), RelativePosition::new(5.0, 7.0));
}

#[test]
fn a_resize_says_the_new_size_with_the_scale_factor_known() {
    let mut inner = inner();
    inner.scale_factor = 2.0;

    let events = run(
        &mut inner,
        SIZE,
        vec![WindowEvent::SurfaceResized(PhysicalSize::new(30, 40))],
    );

    assert!(matches!(
        events.as_slice(),
        [WinitEvent::Resized { size, scale_factor }] if *size == (30, 40).into() && *scale_factor == 2.0
    ));
}

#[test]
fn a_redraw_a_close_and_the_focus_are_passed_on() {
    let events = run(
        &mut inner(),
        SIZE,
        vec![
            WindowEvent::RedrawRequested,
            WindowEvent::CloseRequested,
            WindowEvent::Focused(true),
            WindowEvent::Focused(false),
            WindowEvent::Destroyed,
        ],
    );

    assert!(matches!(
        events.as_slice(),
        [
            WinitEvent::Redraw,
            WinitEvent::CloseRequested,
            WinitEvent::Focus(true),
            WinitEvent::Focus(false)
        ]
    ));
}

#[test]
fn a_mouse_that_moves_is_an_absolute_motion_relative_to_the_surface() {
    let events = one(WindowEvent::PointerMoved {
        device_id: None,
        position: PhysicalPosition::new(50.0, 25.0),
        primary: true,
        source: PointerSource::Mouse,
    });

    let [WinitEvent::Input(InputEvent::PointerMotionAbsolute { event })] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!((event.x(), event.y()), (50.0, 25.0));
    assert_eq!((event.x_transformed(200), event.y_transformed(100)), (50.0, 25.0));
}

#[test]
fn a_finger_that_moves_is_a_touch_motion_of_its_slot() {
    let events = one(WindowEvent::PointerMoved {
        device_id: None,
        position: PhysicalPosition::new(50.0, 25.0),
        primary: true,
        source: PointerSource::Touch {
            finger_id: finger(),
            force: None,
        },
    });

    let [WinitEvent::Input(InputEvent::TouchMotion { event })] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(event.slot(), TouchSlot::from(Some(7)));
    assert_eq!((event.x_transformed(200), event.y_transformed(100)), (50.0, 25.0));
}

#[test]
fn a_mouse_button_is_a_button_with_its_state() {
    let button = |state| {
        one(WindowEvent::PointerButton {
            device_id: None,
            state,
            position: PhysicalPosition::new(1.0, 2.0),
            primary: true,
            button: ButtonSource::Mouse(MouseButton::Middle),
            is_macos_activation_click: false,
        })
    };

    for state in [ElementState::Pressed, ElementState::Released] {
        let events = button(state);
        let [WinitEvent::Input(InputEvent::PointerButton { event })] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(event.button_code(), 0x112);
        assert_eq!(PointerButtonEvent::state(event), ButtonState::from(state));
    }
}

#[test]
fn a_finger_that_goes_down_is_a_touch_down_where_it_touched_scaled_by_height_for_y() {
    let events = one(WindowEvent::PointerButton {
        device_id: None,
        state: ElementState::Pressed,
        position: PhysicalPosition::new(50.0, 25.0),
        primary: true,
        button: ButtonSource::Touch {
            finger_id: finger(),
            force: None,
        },
        is_macos_activation_click: false,
    });

    let [WinitEvent::Input(InputEvent::TouchDown { event })] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(event.slot(), TouchSlot::from(Some(7)));
    assert_eq!((event.x(), event.y()), (50.0, 25.0));
    assert_eq!(
        (event.x_transformed(200), event.y_transformed(100)),
        (50.0, 25.0),
        "y is a fraction of the height, not of the width"
    );
}

#[test]
fn a_finger_that_goes_up_moves_to_where_it_left_and_then_goes_up() {
    let events = one(WindowEvent::PointerButton {
        device_id: None,
        state: ElementState::Released,
        position: PhysicalPosition::new(50.0, 25.0),
        primary: true,
        button: ButtonSource::Touch {
            finger_id: finger(),
            force: None,
        },
        is_macos_activation_click: false,
    });

    let [
        WinitEvent::Input(InputEvent::TouchMotion { event: moved }),
        WinitEvent::Input(InputEvent::TouchUp { event: up }),
    ] = events.as_slice()
    else {
        panic!("{events:?}");
    };
    assert_eq!(moved.slot(), TouchSlot::from(Some(7)));
    assert_eq!(
        (moved.x_transformed(200), moved.y_transformed(100)),
        (50.0, 25.0),
        "y is a fraction of the height, not of the width"
    );
    assert_eq!(up.slot(), TouchSlot::from(Some(7)));
}

#[test]
fn a_finger_that_leaves_the_window_cancels_its_touch_and_a_mouse_does_not() {
    let leave = |kind| {
        one(WindowEvent::PointerLeft {
            device_id: None,
            position: None,
            primary: true,
            kind,
        })
    };

    let events = leave(PointerKind::Touch(finger()));
    let [WinitEvent::Input(InputEvent::TouchCancel { event })] = events.as_slice() else {
        panic!("{events:?}");
    };

    assert_eq!(event.slot(), TouchSlot::from(Some(7)));
    assert!(leave(PointerKind::Mouse).is_empty());
}

#[test]
fn a_wheel_is_passed_on_with_its_delta_and_source() {
    let events = one(WindowEvent::MouseWheel {
        device_id: None,
        delta: MouseScrollDelta::LineDelta(0.0, 1.0),
        phase: TouchPhase::Moved,
        source: ScrollSource::Wheel,
    });

    let [WinitEvent::Input(InputEvent::PointerAxis { event })] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(event.amount_v120(Axis::Vertical), Some(-120.0));
    assert_eq!(event.source(), AxisSource::Wheel);
}
