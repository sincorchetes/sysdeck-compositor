// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The type and the state of a drag and drop grab

use super::*;

/// Type of interaction that started a DnD grab
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GrabType {
    /// Pointer input was validated for the requested grab
    Pointer,
    /// Touch input was validated for the requested grab
    Touch,
}

/// Grab during a client-initiated DnD operation.
pub struct DnDGrab<D: SeatHandler, S: Source, F: DndFocus<D> + 'static> {
    #[cfg(feature = "wayland_frontend")]
    pub(super) dh: DisplayHandle,
    pub(super) pointer_start_data: Option<PointerGrabStartData<D>>,
    pub(super) touch_start_data: Option<TouchGrabStartData<D>>,
    pub(super) last_position: Point<f64, Logical>,
    pub(super) data_source: Arc<S>,
    pub(super) current_focus: Option<F>,
    pub(super) offer_data: Option<F::OfferData<S>>,
    pub(super) seat: Seat<D>,
    pub(super) should_drop: bool,
}

impl<D, S, F> fmt::Debug for DnDGrab<D, S, F>
where
    D: SeatHandler + 'static,
    S: Source + fmt::Debug,
    F: DndFocus<D> + fmt::Debug + 'static,
    F::OfferData<S>: fmt::Debug + 'static,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut f = f.debug_struct("DnDGrab");

        #[cfg(feature = "wayland_frontend")]
        {
            f.field("dh", &self.dh);
        }

        f.field("pointer_start_data", &self.pointer_start_data)
            .field("touch_start_data", &self.touch_start_data)
            .field("last_position", &self.last_position)
            .field("data_source", &self.data_source)
            .field("current_focus", &self.current_focus)
            .field("offer_data", &self.offer_data)
            .field("seat", &self.seat)
            .finish()
    }
}
