// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Tablet pad events.

use super::*;

/// Common functions all TabletPad-Events implement.
pub trait TabletPadEvent {
    /// Returns the mode the button, ring, or strip that triggered this event is in, at the time of the event.
    fn mode(&self) -> u32;
}

impl TabletPadEvent for UnusedEvent {
    fn mode(&self) -> u32 {
        match *self {}
    }
}

/// Signals that a pad has changed a logical button state on a device with the DeviceCapability::TabletPad capability.
pub trait TabletPadButtonEvent<B: InputBackend>: TabletPadEvent + Event<B> {
    /// Return the button number that triggered this event, starting at 0.
    fn button(&self) -> u32;
    /// Return the button state of the event.
    fn button_state(&self) -> ButtonState;
}

impl<B: InputBackend> TabletPadButtonEvent<B> for UnusedEvent {
    fn button(&self) -> u32 {
        match *self {}
    }

    fn button_state(&self) -> ButtonState {
        match *self {}
    }
}

/// Source of a tablet pad ring interaction
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq)]
pub enum TabletPadRingSource {
    /// The source of the interaction is unknown
    Unknown,
    /// The interaction is performed with a finger
    Finger,
}

/// Signals that a ring on a device with the DeviceCapability::TabletPad capability changed state.
pub trait TabletPadRingEvent<B: InputBackend>: TabletPadEvent + Event<B> {
    /// Returns the number of the ring that has changed state, with 0 being the first ring.
    fn number(&self) -> u32;
    /// Returns the current position of the ring, in degrees clockwise from the northern-most point of the ring in the tablet’s current logical orientation.
    fn position(&self) -> Option<f64>;
    /// Returns the source of the interaction with the ring.
    fn source(&self) -> TabletPadRingSource;
}

impl<B: InputBackend> TabletPadRingEvent<B> for UnusedEvent {
    fn number(&self) -> u32 {
        match *self {}
    }

    fn position(&self) -> Option<f64> {
        match *self {}
    }

    fn source(&self) -> TabletPadRingSource {
        match *self {}
    }
}

/// Source of a tablet pad strip interaction
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq)]
pub enum TabletPadStripSource {
    /// The source of the interaction is unknown
    Unknown,
    /// The interaction is performed with a finger
    Finger,
}

/// Signals that a strip on a device with the DeviceCapability::TabletPad capability changed state.
pub trait TabletPadStripEvent<B: InputBackend>: TabletPadEvent + Event<B> {
    /// Returns the number of the strip that has changed state, with 0 being the first strip.
    fn number(&self) -> u32;
    /// Returns the current position of the strip, normalized to the range [0, 1],
    /// with 0 being the top/left-most point in the tablet’s current logical orientation.
    fn position(&self) -> Option<f64>;
    /// Returns the source of the interaction with the strip.
    fn source(&self) -> TabletPadStripSource;
}

impl<B: InputBackend> TabletPadStripEvent<B> for UnusedEvent {
    fn number(&self) -> u32 {
        match *self {}
    }

    fn position(&self) -> Option<f64> {
        match *self {}
    }

    fn source(&self) -> TabletPadStripSource {
        match *self {}
    }
}
