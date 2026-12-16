// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The gesture events of the winit backend

use super::*;

/// Winit-Backend internal event wrapping `winit`'s types into a [`GesturePinchBeginEvent`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WinitGesturePinchBeginEvent {
    pub(crate) time: InputTime,
}

impl Event<WinitInput> for WinitGesturePinchBeginEvent {
    fn time(&self) -> InputTime {
        self.time
    }

    fn device(&self) -> WinitVirtualDevice {
        WinitVirtualDevice
    }
}

impl GestureBeginEvent<WinitInput> for WinitGesturePinchBeginEvent {
    fn fingers(&self) -> u32 {
        // Libinput only reports pinch gestures with 2 fingers, and winit-wayland also filters fingers != 2.
        2
    }
}

impl GesturePinchBeginEvent<WinitInput> for WinitGesturePinchBeginEvent {}

/// Winit-Backend internal event wrapping `winit`'s types into a [`GesturePinchUpdateEvent`]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WinitGesturePinchUpdateEvent {
    pub(crate) time: InputTime,
    pub(crate) scale: f64,
    pub(crate) rotation: f64,
    pub(crate) delta_x: f64,
    pub(crate) delta_y: f64,
}

impl Event<WinitInput> for WinitGesturePinchUpdateEvent {
    fn time(&self) -> InputTime {
        self.time
    }

    fn device(&self) -> WinitVirtualDevice {
        WinitVirtualDevice
    }
}

impl GesturePinchUpdateEvent<WinitInput> for WinitGesturePinchUpdateEvent {
    fn scale(&self) -> f64 {
        self.scale
    }

    fn delta_x(&self) -> f64 {
        self.delta_x
    }

    fn delta_y(&self) -> f64 {
        self.delta_y
    }

    fn rotation(&self) -> f64 {
        self.rotation
    }
}

/// Winit-Backend internal event wrapping `winit`'s types into a [`GesturePinchEndEvent`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WinitGesturePinchEndEvent {
    pub(crate) time: InputTime,
    pub(crate) cancelled: bool,
}

impl Event<WinitInput> for WinitGesturePinchEndEvent {
    fn time(&self) -> InputTime {
        self.time
    }

    fn device(&self) -> WinitVirtualDevice {
        WinitVirtualDevice
    }
}

impl GestureEndEvent<WinitInput> for WinitGesturePinchEndEvent {
    fn cancelled(&self) -> bool {
        self.cancelled
    }
}

impl GesturePinchEndEvent<WinitInput> for WinitGesturePinchEndEvent {}

/// Winit-Backend internal event wrapping `winit`'s types into a [`GestureHoldBeginEvent`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WinitGestureHoldBeginEvent {
    pub(crate) time: InputTime,
}

impl Event<WinitInput> for WinitGestureHoldBeginEvent {
    fn time(&self) -> InputTime {
        self.time
    }

    fn device(&self) -> WinitVirtualDevice {
        WinitVirtualDevice
    }
}

impl GestureBeginEvent<WinitInput> for WinitGestureHoldBeginEvent {
    fn fingers(&self) -> u32 {
        // winit's HoldGesture carries no finger count; winit-wayland drops 1-finger holds, so every hold observed here has ≥ 2 fingers.
        2
    }
}

impl GestureHoldBeginEvent<WinitInput> for WinitGestureHoldBeginEvent {}

/// Winit-Backend internal event wrapping `winit`'s types into a [`GestureHoldEndEvent`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WinitGestureHoldEndEvent {
    pub(crate) time: InputTime,
    pub(crate) cancelled: bool,
}

impl Event<WinitInput> for WinitGestureHoldEndEvent {
    fn time(&self) -> InputTime {
        self.time
    }

    fn device(&self) -> WinitVirtualDevice {
        WinitVirtualDevice
    }
}

impl GestureEndEvent<WinitInput> for WinitGestureHoldEndEvent {
    fn cancelled(&self) -> bool {
        self.cancelled
    }
}

impl GestureHoldEndEvent<WinitInput> for WinitGestureHoldEndEvent {}
