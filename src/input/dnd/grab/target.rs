// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The target of a drag and drop and the handler of its grab

use super::*;

/// Enum over DndFocus candidates receiving a drop from `DnDGrab`
pub enum DndTarget<'a, D: SeatHandler> {
    /// A Pointer-based DnDGrab ended on a `D::PointerFocus`
    Pointer(&'a D::PointerFocus),
    /// A Touch-based DnDGrab ended on a `D::TouchFocus`
    Touch(&'a D::TouchFocus),
}

impl<D: SeatHandler> fmt::Debug for DndTarget<'_, D>
where
    D::PointerFocus: fmt::Debug,
    D::TouchFocus: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pointer(p) => f.debug_tuple("DndTarget::Pointer").field(p).finish(),
            Self::Touch(t) => f.debug_tuple("DndTarget::Touch").field(t).finish(),
        }
    }
}

impl<'a, D: SeatHandler> DndTarget<'a, D> {
    /// Returns the contained `Pointer`-value, consuming `self``.
    ///
    /// ## Panics
    ///
    /// Panics if the self value equals `Touch`.
    pub fn unwrap_pointer(self) -> &'a D::PointerFocus {
        match self {
            DndTarget::Pointer(p) => p,
            DndTarget::Touch(_) => panic!("unwrap_pointer on touch-based dnd grab target"),
        }
    }

    /// Returns the contained `Touch`-value, consuming `self``.
    ///
    /// ## Panics
    ///
    /// Panics if the self value equals `Pointer`.
    pub fn unwrap_touch(self) -> &'a D::TouchFocus {
        match self {
            DndTarget::Pointer(_) => panic!("unwrap_pointer on pointer-based dnd grab target"),
            DndTarget::Touch(t) => t,
        }
    }
}

impl<'a, F, D: SeatHandler<PointerFocus = F, TouchFocus = F>> DndTarget<'a, D> {
    /// Returns the contained value consuming `self`.
    pub fn into_inner(self) -> &'a F {
        match self {
            DndTarget::Pointer(p) => p,
            DndTarget::Touch(t) => t,
        }
    }
}

/// Events that are generated during drag'n'drop
pub trait DndGrabHandler: SeatHandler + Sized {
    /// The drag'n'drop action was finished by the user releasing the pointer button / touch inputs.
    ///
    /// At this point, any icon should be removed.
    ///
    /// * `target` - The target that the contents were dropped on.
    /// * `validated` - Whether the drop offer was negotiated and accepted.
    /// * `seat` - The seat on which the DnD action was finished.
    /// * `location` - The location the drop was finished at
    fn dropped(
        &mut self,
        target: Option<DndTarget<'_, Self>>,
        validated: bool,
        seat: Seat<Self>,
        location: Point<f64, Logical>,
    ) {
        let _ = (target, validated, seat, location);
    }

    /// The grab was cancelled by removing the grab by some means other than releasing the mouse
    /// button or touch up.
    fn cancelled(&mut self, seat: Seat<Self>, location: Point<f64, Logical>) {
        let _ = (seat, location);
    }
}
