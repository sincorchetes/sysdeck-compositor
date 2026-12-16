// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The time, the devices and the base event trait

use super::*;

/// Input timestamp in microseconds, with an undefined base.
///
/// Libinput does not guarantee that timestamps always increase monotonically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InputTime(pub(super) u64);

impl InputTime {
    /// Current input time, for synthesizing input events that do not come from
    /// the input backend.
    ///
    /// This assumes the input backend uses `CLOCK_MONOTONIC` timestamps. This
    /// is guaranteed by `libinput` and `libei` timestamps, but is not required
    /// by Wayland itself. In practice, this should be true across backends.
    pub fn now() -> Self {
        Self::from_millis(Clock::<Monotonic>::new().now().as_millis())
    }

    /// Input time from milliseconds
    pub fn from_millis(milliseconds: u32) -> Self {
        Self(u64::from(milliseconds) * 1000)
    }

    /// Input time from microseconds
    pub fn from_micros(microseconds: u64) -> Self {
        Self(microseconds)
    }

    /// Input time in milliseconds
    pub fn millis(&self) -> u32 {
        (self.0 / 1000) as u32
    }

    /// Input time in microseconds
    pub fn micros(&self) -> u64 {
        self.0
    }
}

/// Trait for generic functions every input device does provide
pub trait Device: PartialEq + Eq + std::hash::Hash {
    /// Backend-specific identifier for this device.
    ///
    /// Unique within a single backend instance at a point in time, but not
    /// guaranteed to be globally unique across different backends.
    fn id(&self) -> String;
    /// Human-readable name of the device
    fn name(&self) -> String;
    /// Test if this device has a specific capability
    fn has_capability(&self, capability: DeviceCapability) -> bool;

    /// Returns device USB (product,vendor) id
    fn usb_id(&self) -> Option<(u32, u32)>;

    /// Returns the syspath of the device.
    ///
    /// The path is an absolute path and includes the sys mount point.
    fn syspath(&self) -> Option<PathBuf>;
}

/// Set of input types a device may provide
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)] // self explanatory
pub enum DeviceCapability {
    Keyboard,
    Pointer,
    Touch,
    TabletTool,
    TabletPad,
    Gesture,
    Switch,
}

/// Trait for generic functions every input event does provide
pub trait Event<B: InputBackend> {
    /// Timestamp in microseconds, with an undefined base.
    ///
    /// Libinput does not guarantee that timestamps always increase monotonically.
    // # TODO:
    // - check if events can even arrive out of order.
    // - Make stronger time guarantees, if possible
    fn time(&self) -> InputTime;

    /// Returns the device, that generated this event
    fn device(&self) -> B::Device;
}

/// Used to mark events never emitted by an [`InputBackend`] implementation.
///
/// Implements all event types and can be used in place for any [`Event`] type,
/// that is not used by an [`InputBackend`] implementation. Initialization is not
/// possible, making accidental use impossible and enabling a lot of possible
/// compiler optimizations.
#[derive(Debug)]
pub enum UnusedEvent {}

impl<B: InputBackend> Event<B> for UnusedEvent {
    fn time(&self) -> InputTime {
        match *self {}
    }

    fn device(&self) -> B::Device {
        match *self {}
    }
}
