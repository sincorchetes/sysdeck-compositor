// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The events of a tablet tool

use super::*;

/// Proximity in event.
#[derive(Debug, Clone)]
pub struct ProximityInEvent {
    /// Location of the tool in compositor space
    pub location: Point<f64, Logical>,
    /// Axis frame to send along with the proximity in
    pub axis: Option<AxisFrame>,
    /// Serial of the event
    pub serial: Serial,
    /// Timestamp of the event, with microsecond granularity
    pub time: InputTime,
}

/// Proximity out event.
#[derive(Debug, Clone)]
pub struct ProximityOutEvent {
    /// Serial of the event
    pub serial: Serial,
    /// Timestamp of the event, with microsecond granularity
    pub time: InputTime,
}

/// Tablet tool motion event
#[derive(Debug, Clone)]
pub struct MotionEvent {
    /// Location of the tool in compositor space
    pub location: Point<f64, Logical>,
    /// Serial of the event
    pub serial: Serial,
    /// Timestamp of the event, with microsecond granularity
    pub time: InputTime,
}

/// Tablet tool button event
///
/// Tool button click and release event. The location of the click is given by the last motion or
/// proximity in event.
#[derive(Debug, Clone)]
pub struct ButtonEvent {
    /// Serial of the event
    pub serial: Serial,
    /// Button that produced the event
    pub button: u32,
    /// Physical state of the button
    pub state: ButtonState,
    /// Timestamp of the event, with microsecond granularity
    pub time: InputTime,
}

/// Tip down event.
///
/// The location of the tool is given by the last motion or proximity in event.
#[derive(Debug, Clone)]
pub struct DownEvent {
    /// Serial of the event
    pub serial: Serial,
    /// Timestamp of the event, with microsecond granularity
    pub time: InputTime,
}

/// Tip up event.
///
/// The location of the tool is given by the last motion or proximity in event.
#[derive(Debug, Clone)]
pub struct UpEvent {
    /// Serial of the event
    pub serial: Serial,
    /// Timestamp of the event, with microsecond granularity
    pub time: InputTime,
}

/// A frame of tablet tool axis events.
/// Frames of axis events should be considered as one logical action.
///
/// Can be used with the builder pattern, e.g.:
///
/// ```ignore
/// AxisFrame::new()
///     .pressure(0.5)
///     .distance(0.0)
///     .tilt(15.0, 25.0);
/// ```
#[must_use = "AxisFrame uses a builder-like pattern, so its result must be used"]
#[derive(Clone, Debug, Default)]
pub struct AxisFrame {
    /// Changes in the pressure axis of the tool
    pub pressure: Option<f64>,
    /// Changes in the distance axis
    pub distance: Option<f64>,
    /// Changes in the tool tilt
    pub tilt: Option<(f64, f64)>,
    /// Changes in the tool's z-rotation
    pub rotation: Option<f64>,
    /// Changes in the tool's slider position
    pub slider: Option<f64>,
    /// Changes in the tool's wheel position
    pub wheel: Option<(f64, i32)>,
}

impl AxisFrame {
    /// Create a new frame of axis events
    pub fn new() -> Self {
        Default::default()
    }

    /// Value of the pressure event.
    pub fn pressure(self, pressure: f64) -> Self {
        Self {
            pressure: Some(pressure),
            ..self
        }
    }

    /// Value of the distance event.
    pub fn distance(self, distance: f64) -> Self {
        Self {
            distance: Some(distance),
            ..self
        }
    }

    /// Value of the tool tilt
    pub fn tilt(self, tilt_x: f64, tilt_y: f64) -> Self {
        Self {
            tilt: Some((tilt_x, tilt_y)),
            ..self
        }
    }

    /// Value in the tool's z-rotation
    pub fn rotation(self, rotation: f64) -> Self {
        Self {
            rotation: Some(rotation),
            ..self
        }
    }

    /// Value of the tool's slider position
    pub fn slider(self, slider: f64) -> Self {
        Self {
            slider: Some(slider),
            ..self
        }
    }

    /// Value of the tool's wheel
    pub fn wheel(self, degrees: f64, clicks: i32) -> Self {
        Self {
            wheel: Some((degrees, clicks)),
            ..self
        }
    }
}
