// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The pointer constraints of the compositor of the fuzzer: it records what clients ask, and the client driven by
//! hand to activate and read the constraints

use wayland_server::protocol::wl_surface::WlSurface;

use super::{client::FuzzClient, state::FuzzState};
use crate::{
    input::pointer::PointerHandle,
    utils::{Logical, Point},
    wayland::pointer_constraints::{
        ConstraintRemove, PointerConstraint, PointerConstraintsHandler, with_pointer_constraint,
    },
};

/// What the compositor was told about the constraints
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ConstraintCall {
    New,
    /// The client destroyed it
    Destroyed,
    /// The pointer left the surface
    PointerLeft,
    Hint(f64, f64),
}

impl PointerConstraintsHandler for FuzzState {
    fn new_constraint(&mut self, _surface: &WlSurface, _pointer: &PointerHandle<Self>) {
        self.input.constraints.push(ConstraintCall::New);
    }

    fn remove_constraint(
        &mut self,
        _surface: &WlSurface,
        _pointer: &PointerHandle<Self>,
        reason: ConstraintRemove,
    ) {
        self.input.constraints.push(match reason {
            ConstraintRemove::Destroyed(_) => ConstraintCall::Destroyed,
            ConstraintRemove::PointerLeave(_) => ConstraintCall::PointerLeft,
        });
    }

    fn cursor_position_hint(
        &mut self,
        _surface: &WlSurface,
        _pointer: &PointerHandle<Self>,
        location: Point<f64, Logical>,
    ) {
        self.input
            .constraints
            .push(ConstraintCall::Hint(location.x, location.y));
    }
}

/// What a constraint is, as the compositor sees it
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ConstraintView {
    pub(crate) locked: bool,
    pub(crate) active: bool,
    /// How many rectangles its region has, if it has one
    pub(crate) region: Option<usize>,
    pub(crate) hint: Option<(f64, f64)>,
}

impl FuzzClient {
    /// What the compositor was told about the constraints, oldest first
    #[cfg(test)]
    pub(crate) fn constraint_calls(&self) -> Vec<ConstraintCall> {
        self.state.input.constraints.clone()
    }

    fn constraint_pointer(&self) -> PointerHandle<FuzzState> {
        self.selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer")
    }

    /// The constraint of the surface for the pointer, if there is one
    #[cfg(test)]
    pub(crate) fn constraint_of(&self, surface: u32) -> Option<ConstraintView> {
        let surface = self.resource::<WlSurface>(surface);
        with_pointer_constraint::<FuzzState, _, _>(&surface, &self.constraint_pointer(), |constraint| {
            let constraint = constraint?;
            let (locked, hint) = match &*constraint {
                PointerConstraint::Locked(locked) => {
                    (true, locked.cursor_position_hint().map(|p| (p.x, p.y)))
                }
                PointerConstraint::Confined(_) => (false, None),
            };
            Some(ConstraintView {
                locked,
                active: constraint.is_active(),
                region: constraint.region().map(|region| region.rects.len()),
                hint,
            })
        })
    }

    /// The compositor lets the constraint work
    #[cfg(test)]
    pub(crate) fn activate_constraint(&mut self, surface: u32) {
        let surface = self.resource::<WlSurface>(surface);
        with_pointer_constraint::<FuzzState, _, _>(&surface, &self.constraint_pointer(), |constraint| {
            constraint.expect("a constraint").activate();
        });
    }

    /// The compositor stops the constraint
    #[cfg(test)]
    pub(crate) fn deactivate_constraint(&mut self, surface: u32) {
        let surface = self.resource::<WlSurface>(surface);
        with_pointer_constraint::<FuzzState, _, _>(&surface, &self.constraint_pointer(), |constraint| {
            constraint.expect("a constraint").deactivate();
        });
    }
}
