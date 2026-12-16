// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The tablet seat trait and the handler of a tablet seat

use super::*;

/// Extends [`Seat`] with graphic tablet specific functionality
pub trait TabletSeatTrait<D: TabletSeatHandler> {
    /// Get tablet seat associated with this seat
    fn tablet_seat(&self) -> TabletSeat<D>;
}

/// Extends [`Seat`] with graphic tablet specific functionality.
impl<D: SeatHandler + TabletSeatHandler + 'static> TabletSeatTrait<D> for Seat<D> {
    fn tablet_seat(&self) -> TabletSeat<D> {
        let user_data = self.user_data();
        user_data.get_or_insert_threadsafe(TabletSeat::default).clone()
    }
}

/// Handler trait for Tablet Seats
pub trait TabletSeatHandler: SeatHandler + Sized {
    /// Type used to represent the target currently holding the tablet's tool focus
    type ToolFocus: TabletToolTarget<Self> + PartialEq + Clone + 'static;

    /// Callback that will be notified whenever a client requests to set a custom tool image.
    fn tablet_tool_image(&mut self, tool: &TabletToolDescriptor, image: CursorImageStatus) {
        let _ = tool;
        let _ = image;
    }

    /// Provides the implicit tool grab for down events
    ///
    /// When the user presses down a tool, an implicit grab is installed. If your
    /// compositor needs custom behavior for this grab, you can implement this trait item and
    /// return your own [`TabletToolGrab`] implementation.
    fn down_grab(&mut self, start_data: TabletToolGrabStartData<Self>) -> impl TabletToolGrab<Self> {
        DownGrab::new(start_data)
    }
}
