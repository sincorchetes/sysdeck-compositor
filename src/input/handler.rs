// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The handler trait of a seat

use super::*;

/// Handler trait for Seats
pub trait SeatHandler: Sized + 'static {
    /// Type used to represent the target currently holding the keyboard focus
    type KeyboardFocus: KeyboardTarget<Self> + PartialEq + Clone + 'static;
    /// Type used to represent the target currently holding the pointer focus
    type PointerFocus: PointerTarget<Self> + PartialEq + Clone + 'static;
    /// Type used to represent the target currently holding the touch focus
    type TouchFocus: TouchTarget<Self> + PartialEq + Clone + 'static;

    /// [SeatState] getter
    fn seat_state(&mut self) -> &mut SeatState<Self>;

    /// Callback that will be notified whenever the focus of the seat changes.
    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&Self::KeyboardFocus>) {}

    /// Callback that will be notified whenever a client requests to set a custom cursor image.
    fn cursor_image(&mut self, _seat: &Seat<Self>, _image: CursorImageStatus) {}

    /// Callback that will be notified whenever the keyboard led state changes.
    fn led_state_changed(&mut self, _seat: &Seat<Self>, _led_state: LedState) {}

    /// Provides the implicit pointer grab for clicks
    ///
    /// When the user presses a pointer button, an implicit pointer grab is installed. If your
    /// compositor needs custom behavior for this grab, you can implement this trait item and
    /// return your own [`PointerGrab`] implementation.
    fn click_grab(&mut self, start_data: PointerGrabStartData<Self>) -> impl PointerGrab<Self> {
        ClickGrab::new(start_data)
    }

    /// Provides the implicit touch grab for down events
    ///
    /// When the user presses down on the touchscreen, an implicit grab is installed. If your
    /// compositor needs custom behavior for this grab, you can implement this trait item and
    /// return your own [`TouchGrab`] implementation.
    fn touch_down_grab(&mut self, start_data: TouchGrabStartData<Self>) -> impl TouchGrab<Self> {
        TouchDownGrab::new(start_data)
    }
}
