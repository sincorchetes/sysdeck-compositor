// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The conversions of winit types and the InputBackend impl

use super::*;

impl From<ElementState> for KeyState {
    #[inline]
    fn from(state: ElementState) -> Self {
        match state {
            ElementState::Pressed => KeyState::Pressed,
            ElementState::Released => KeyState::Released,
        }
    }
}

impl From<ElementState> for ButtonState {
    #[inline]
    fn from(state: ElementState) -> Self {
        match state {
            ElementState::Pressed => ButtonState::Pressed,
            ElementState::Released => ButtonState::Released,
        }
    }
}

/// Position relative to the source window, so each coordinate lays inside
/// the range from [0;1].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RelativePosition {
    /// Position of the `x` relative to the window.
    pub(super) x: f64,
    /// Position of the `y` relative to the window.
    pub(super) y: f64,
}

impl RelativePosition {
    pub(crate) fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl InputBackend for WinitInput {
    type Device = WinitVirtualDevice;
    type KeyboardKeyEvent = WinitKeyboardInputEvent;
    type PointerAxisEvent = WinitMouseWheelEvent;
    type PointerButtonEvent = WinitMouseInputEvent;
    type PointerMotionEvent = UnusedEvent;
    type PointerMotionAbsoluteEvent = WinitMouseMovedEvent;

    type GestureSwipeBeginEvent = UnusedEvent;
    type GestureSwipeUpdateEvent = UnusedEvent;
    type GestureSwipeEndEvent = UnusedEvent;
    type GesturePinchBeginEvent = WinitGesturePinchBeginEvent;
    type GesturePinchUpdateEvent = WinitGesturePinchUpdateEvent;
    type GesturePinchEndEvent = WinitGesturePinchEndEvent;
    type GestureHoldBeginEvent = WinitGestureHoldBeginEvent;
    type GestureHoldEndEvent = WinitGestureHoldEndEvent;

    type TouchDownEvent = WinitTouchStartedEvent;
    type TouchUpEvent = WinitTouchEndedEvent;
    type TouchMotionEvent = WinitTouchMovedEvent;
    type TouchCancelEvent = WinitTouchCancelledEvent;
    type TouchFrameEvent = UnusedEvent;
    type TabletToolAxisEvent = UnusedEvent;
    type TabletToolProximityEvent = UnusedEvent;
    type TabletToolTipEvent = UnusedEvent;
    type TabletToolButtonEvent = UnusedEvent;
    type TabletPadButtonEvent = UnusedEvent;
    type TabletPadRingEvent = UnusedEvent;
    type TabletPadStripEvent = UnusedEvent;

    type SwitchToggleEvent = UnusedEvent;

    type SpecialEvent = UnusedEvent;
}

/// The last evdev button code before the joystick range (`BTN_JOYSTICK`, 0x120)
pub(super) const LAST_MOUSE_BUTTON: u32 = 0x11f;

/// The evdev code of a mouse button of winit
///
/// The buttons winit numbers from the sixth on have no name in evdev; they take the codes after
/// `BTN_TASK` (0x117) and stop at the end of the mouse range, so a code is never made up from a
/// winit index.
pub(super) fn evdev_button_code(button: WinitMouseButton) -> u32 {
    const BTN_TASK: u32 = 0x117;
    match button {
        WinitMouseButton::Left => 0x110,
        WinitMouseButton::Right => 0x111,
        WinitMouseButton::Middle => 0x112,
        WinitMouseButton::Forward => 0x115,
        WinitMouseButton::Back => 0x116,
        other => BTN_TASK
            .saturating_add((other as u32).saturating_sub(WinitMouseButton::Button6 as u32))
            .min(LAST_MOUSE_BUTTON),
    }
}

#[cfg(test)]
mod button_tests {
    use super::{LAST_MOUSE_BUTTON, WinitMouseButton, evdev_button_code};

    #[test]
    fn named_buttons_keep_their_evdev_codes() {
        assert_eq!(evdev_button_code(WinitMouseButton::Left), 0x110);
        assert_eq!(evdev_button_code(WinitMouseButton::Back), 0x116);
        assert_eq!(evdev_button_code(WinitMouseButton::Forward), 0x115);
    }

    #[test]
    fn the_other_buttons_follow_btn_task_and_stay_in_the_mouse_range() {
        assert_eq!(evdev_button_code(WinitMouseButton::Button6), 0x117);
        assert_eq!(evdev_button_code(WinitMouseButton::Button7), 0x118);
        assert_eq!(evdev_button_code(WinitMouseButton::Button31), LAST_MOUSE_BUTTON);
    }
}
