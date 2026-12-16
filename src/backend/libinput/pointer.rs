// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Pointer events of the libinput backend

use super::*;

/// Generic pointer scroll event from libinput
#[derive(Debug, PartialEq, Eq, Hash)]
pub enum PointerScrollAxis {
    /// Scroll event from pointer wheel
    Wheel(event::pointer::PointerScrollWheelEvent),
    /// Scroll event from pointer finger
    Finger(event::pointer::PointerScrollFingerEvent),
    /// Continuous scroll event
    Continuous(event::pointer::PointerScrollContinuousEvent),
}

impl PointerScrollAxis {
    pub(super) fn has_axis(&self, axis: event::pointer::Axis) -> bool {
        use input::event::pointer::PointerScrollEvent;
        match self {
            Self::Wheel(evt) => evt.has_axis(axis),
            Self::Finger(evt) => evt.has_axis(axis),
            Self::Continuous(evt) => evt.has_axis(axis),
        }
    }
}

impl backend::Event<LibinputInputBackend> for PointerScrollAxis {
    fn time(&self) -> InputTime {
        InputTime::from_micros(match self {
            Self::Wheel(evt) => event::pointer::PointerEventTrait::time_usec(evt),
            Self::Finger(evt) => event::pointer::PointerEventTrait::time_usec(evt),
            Self::Continuous(evt) => event::pointer::PointerEventTrait::time_usec(evt),
        })
    }

    fn device(&self) -> libinput::Device {
        match self {
            Self::Wheel(evt) => event::EventTrait::device(evt),
            Self::Finger(evt) => event::EventTrait::device(evt),
            Self::Continuous(evt) => event::EventTrait::device(evt),
        }
    }
}

impl backend::PointerAxisEvent<LibinputInputBackend> for PointerScrollAxis {
    fn amount(&self, axis: Axis) -> Option<f64> {
        use input::event::pointer::PointerScrollEvent;
        let axis = axis.into();
        if self.has_axis(axis) {
            Some(match self {
                Self::Wheel(evt) => evt.scroll_value(axis),
                Self::Finger(evt) => evt.scroll_value(axis),
                Self::Continuous(evt) => evt.scroll_value(axis),
            })
        } else {
            None
        }
    }

    fn amount_v120(&self, axis: Axis) -> Option<f64> {
        let axis = axis.into();
        if self.has_axis(axis) {
            match self {
                Self::Wheel(evt) => Some(evt.scroll_value_v120(axis)),
                Self::Finger(_evt) => None,
                Self::Continuous(_evt) => None,
            }
        } else {
            None
        }
    }

    fn source(&self) -> AxisSource {
        match self {
            Self::Wheel(_) => AxisSource::Wheel,
            Self::Finger(_) => AxisSource::Finger,
            Self::Continuous(_) => AxisSource::Continuous,
        }
    }

    fn relative_direction(&self, _axis: Axis) -> backend::AxisRelativeDirection {
        let device = backend::Event::<LibinputInputBackend>::device(self);
        if device.config_scroll_natural_scroll_enabled() {
            AxisRelativeDirection::Inverted
        } else {
            AxisRelativeDirection::Identical
        }
    }
}

impl backend::Event<LibinputInputBackend> for event::pointer::PointerButtonEvent {
    fn time(&self) -> InputTime {
        InputTime::from_micros(event::pointer::PointerEventTrait::time_usec(self))
    }

    fn device(&self) -> libinput::Device {
        event::EventTrait::device(self)
    }
}

impl backend::PointerButtonEvent<LibinputInputBackend> for event::pointer::PointerButtonEvent {
    fn button_code(&self) -> u32 {
        self.button()
    }

    fn state(&self) -> backend::ButtonState {
        self.button_state().into()
    }
}

impl backend::Event<LibinputInputBackend> for event::pointer::PointerMotionEvent {
    fn time(&self) -> InputTime {
        InputTime::from_micros(event::pointer::PointerEventTrait::time_usec(self))
    }

    fn device(&self) -> libinput::Device {
        event::EventTrait::device(self)
    }
}

impl backend::PointerMotionEvent<LibinputInputBackend> for event::pointer::PointerMotionEvent {
    fn delta_x(&self) -> f64 {
        self.dx()
    }

    fn delta_y(&self) -> f64 {
        self.dy()
    }

    fn delta_x_unaccel(&self) -> f64 {
        self.dx_unaccelerated()
    }

    fn delta_y_unaccel(&self) -> f64 {
        self.dy_unaccelerated()
    }
}

impl backend::Event<LibinputInputBackend> for event::pointer::PointerMotionAbsoluteEvent {
    fn time(&self) -> InputTime {
        InputTime::from_micros(event::pointer::PointerEventTrait::time_usec(self))
    }

    fn device(&self) -> libinput::Device {
        event::EventTrait::device(self)
    }
}

impl backend::PointerMotionAbsoluteEvent<LibinputInputBackend>
    for event::pointer::PointerMotionAbsoluteEvent
{
}

impl backend::AbsolutePositionEvent<LibinputInputBackend> for event::pointer::PointerMotionAbsoluteEvent {
    fn x(&self) -> f64 {
        self.absolute_x()
    }

    fn y(&self) -> f64 {
        self.absolute_y()
    }

    fn x_transformed(&self, width: i32) -> f64 {
        self.absolute_x_transformed(width as u32)
    }

    fn y_transformed(&self, height: i32) -> f64 {
        self.absolute_y_transformed(height as u32)
    }
}

impl<T> backend::GestureBeginEvent<LibinputInputBackend> for T
where
    T: event::gesture::GestureEventTrait + backend::Event<LibinputInputBackend>,
{
    fn fingers(&self) -> u32 {
        self.finger_count() as u32
    }
}

impl<T> backend::GestureEndEvent<LibinputInputBackend> for T
where
    T: event::gesture::GestureEndEvent + backend::Event<LibinputInputBackend>,
{
    fn cancelled(&self) -> bool {
        self.cancelled()
    }
}
