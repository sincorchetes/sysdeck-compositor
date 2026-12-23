// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

fn at(millis: u32) -> InputTime {
    InputTime::from_millis(millis)
}

#[test]
fn the_virtual_device_says_what_it_is() {
    let device = WinitVirtualDevice;

    assert_eq!(device.id(), "winit");
    assert_eq!(device.name(), "winit virtual input");
    assert_eq!(device.usb_id(), None);
    assert_eq!(device.syspath(), None);
    for capability in [
        DeviceCapability::Keyboard,
        DeviceCapability::Pointer,
        DeviceCapability::Touch,
        DeviceCapability::Gesture,
    ] {
        assert!(device.has_capability(capability), "{capability:?}");
    }
    for capability in [
        DeviceCapability::TabletTool,
        DeviceCapability::TabletPad,
        DeviceCapability::Switch,
    ] {
        assert!(!device.has_capability(capability), "{capability:?}");
    }
}

#[test]
fn a_key_has_the_evdev_code_plus_eight_its_state_and_its_count() {
    let event = WinitKeyboardInputEvent {
        time: at(7),
        key: 30,
        count: 3,
        state: ElementState::Pressed,
    };

    assert_eq!(event.time(), at(7));
    assert_eq!(event.key_code().raw(), 38);
    assert_eq!(event.state(), KeyState::Pressed);
    assert_eq!(event.count(), 3);
    assert_eq!(event.device(), WinitVirtualDevice);
    let released = WinitKeyboardInputEvent {
        state: ElementState::Released,
        ..event
    };
    assert_eq!(released.state(), KeyState::Released);
}

#[test]
fn a_button_has_its_evdev_code_and_its_state() {
    let event = WinitMouseInputEvent {
        time: at(9),
        button: WinitMouseButton::Right,
        state: ElementState::Released,
    };

    assert_eq!(event.time(), at(9));
    assert_eq!(event.button_code(), 0x111);
    assert_eq!(PointerButtonEvent::state(&event), ButtonState::Released);
    assert_eq!(event.device(), WinitVirtualDevice);
    assert_eq!(ButtonState::from(ElementState::Pressed), ButtonState::Pressed);
}

#[test]
fn a_pointer_that_moves_has_its_global_position_and_one_scaled_to_the_output() {
    let event = WinitMouseMovedEvent {
        time: at(11),
        position: RelativePosition::new(0.25, 0.5),
        global_position: PhysicalPosition::new(30.0, 40.0),
    };

    assert_eq!(event.time(), at(11));
    assert_eq!((event.x(), event.y()), (30.0, 40.0));
    assert_eq!(event.x_transformed(200), 50.0);
    assert_eq!(event.y_transformed(100), 50.0);
    assert_eq!(event.device(), WinitVirtualDevice);
}

#[test]
fn a_position_outside_the_window_is_not_below_zero() {
    let event = WinitMouseMovedEvent {
        time: at(0),
        position: RelativePosition::new(-0.5, -2.0),
        global_position: PhysicalPosition::new(0.0, 0.0),
    };

    assert_eq!(event.x_transformed(200), 0.0);
    assert_eq!(event.y_transformed(100), 0.0);
}

fn wheel(delta: MouseScrollDelta, source: ScrollSource) -> WinitMouseWheelEvent {
    WinitMouseWheelEvent {
        time: at(13),
        delta,
        source,
    }
}

#[test]
fn a_wheel_in_pixels_gives_the_amounts_negated_and_no_discrete_steps() {
    let event = wheel(
        MouseScrollDelta::PixelDelta(PhysicalPosition::new(3.0, -5.0)),
        ScrollSource::Finger,
    );

    assert_eq!(event.time(), at(13));
    assert_eq!(event.amount(Axis::Horizontal), Some(-3.0));
    assert_eq!(event.amount(Axis::Vertical), Some(5.0));
    assert_eq!(event.amount_v120(Axis::Horizontal), None);
    assert_eq!(event.amount_v120(Axis::Vertical), None);
}

#[test]
fn a_wheel_in_lines_gives_the_steps_as_v120_negated_and_no_amounts() {
    let event = wheel(MouseScrollDelta::LineDelta(1.0, -2.0), ScrollSource::Wheel);

    assert_eq!(event.amount_v120(Axis::Horizontal), Some(-120.0));
    assert_eq!(event.amount_v120(Axis::Vertical), Some(240.0));
    assert_eq!(event.amount(Axis::Horizontal), None);
    assert_eq!(event.amount(Axis::Vertical), None);
    assert_eq!(
        event.relative_direction(Axis::Vertical),
        AxisRelativeDirection::Identical
    );
}

#[test]
fn the_source_of_a_scroll_is_told_apart() {
    let source = |source| wheel(MouseScrollDelta::LineDelta(0.0, 0.0), source).source();

    assert_eq!(source(ScrollSource::Wheel), AxisSource::Wheel);
    assert_eq!(source(ScrollSource::Finger), AxisSource::Finger);
    assert_eq!(source(ScrollSource::Momentum), AxisSource::Continuous);
    assert_eq!(source(ScrollSource::Unknown), AxisSource::Continuous);
}

#[test]
fn a_touch_has_its_slot_its_positions_and_its_time() {
    let started = WinitTouchStartedEvent {
        time: at(15),
        position: RelativePosition::new(0.5, 0.1),
        global_position: PhysicalPosition::new(7.0, 8.0),
        id: 4,
    };
    let moved = WinitTouchMovedEvent {
        time: at(16),
        position: RelativePosition::new(0.5, 0.1),
        global_position: PhysicalPosition::new(9.0, 10.0),
        id: 5,
    };
    let ended = WinitTouchEndedEvent { time: at(17), id: 6 };
    let cancelled = WinitTouchCancelledEvent { time: at(18), id: 7 };

    assert_eq!(started.time(), at(15));
    assert_eq!(started.slot(), TouchSlot::from(Some(4)));
    assert_eq!((started.x(), started.y()), (7.0, 8.0));
    assert_eq!(started.x_transformed(100), 50.0);
    assert_eq!(started.y_transformed(100), 10.0);
    assert_eq!(started.device(), WinitVirtualDevice);
    assert_eq!(moved.time(), at(16));
    assert_eq!(moved.slot(), TouchSlot::from(Some(5)));
    assert_eq!((moved.x(), moved.y()), (9.0, 10.0));
    assert_eq!(moved.x_transformed(100), 50.0);
    assert_eq!(moved.y_transformed(100), 10.0);
    assert_eq!(moved.device(), WinitVirtualDevice);
    assert_eq!(ended.time(), at(17));
    assert_eq!(ended.slot(), TouchSlot::from(Some(6)));
    assert_eq!(ended.device(), WinitVirtualDevice);
    assert_eq!(cancelled.time(), at(18));
    assert_eq!(cancelled.slot(), TouchSlot::from(Some(7)));
    assert_eq!(cancelled.device(), WinitVirtualDevice);
}

#[test]
fn a_touch_outside_the_window_is_not_below_zero() {
    let started = WinitTouchStartedEvent {
        time: at(0),
        position: RelativePosition::new(-1.0, -1.0),
        global_position: PhysicalPosition::new(0.0, 0.0),
        id: 0,
    };
    let moved = WinitTouchMovedEvent {
        time: at(0),
        position: RelativePosition::new(-1.0, -1.0),
        global_position: PhysicalPosition::new(0.0, 0.0),
        id: 0,
    };

    assert_eq!((started.x_transformed(10), started.y_transformed(10)), (0.0, 0.0));
    assert_eq!((moved.x_transformed(10), moved.y_transformed(10)), (0.0, 0.0));
}

#[test]
fn the_gestures_have_their_time_their_values_and_two_fingers() {
    let begin = WinitGesturePinchBeginEvent { time: at(19) };
    let update = WinitGesturePinchUpdateEvent {
        time: at(20),
        scale: 1.5,
        rotation: 10.0,
        delta_x: 2.0,
        delta_y: -3.0,
    };
    let end = WinitGesturePinchEndEvent {
        time: at(21),
        cancelled: true,
    };
    let hold_begin = WinitGestureHoldBeginEvent { time: at(22) };
    let hold_end = WinitGestureHoldEndEvent {
        time: at(23),
        cancelled: false,
    };

    assert_eq!((begin.time(), begin.fingers()), (at(19), 2));
    assert_eq!(update.time(), at(20));
    assert_eq!(
        (
            update.scale(),
            update.rotation(),
            update.delta_x(),
            update.delta_y()
        ),
        (1.5, 10.0, 2.0, -3.0)
    );
    assert_eq!((end.time(), end.cancelled()), (at(21), true));
    assert_eq!((hold_begin.time(), hold_begin.fingers()), (at(22), 2));
    assert_eq!((hold_end.time(), hold_end.cancelled()), (at(23), false));
    for device in [
        begin.device(),
        update.device(),
        end.device(),
        hold_begin.device(),
        hold_end.device(),
    ] {
        assert_eq!(device, WinitVirtualDevice);
    }
}
