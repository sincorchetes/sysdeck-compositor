// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The confined and locked pointer constraints

use super::*;

/// Constraint confining pointer to a region of the surface
#[derive(Debug)]
pub struct ConfinedPointer {
    pub(super) handle: zwp_confined_pointer_v1::ZwpConfinedPointerV1,
    pub(super) region: Option<RegionAttributes>,
    pub(super) pending_region: Option<RegionAttributes>,
    pub(super) lifetime: WEnum<Lifetime>,
    pub(super) active: AtomicBool,
}

impl ConfinedPointer {
    /// Region in which to confine the pointer
    pub fn region(&self) -> Option<&RegionAttributes> {
        self.region.as_ref()
    }
}

/// Constraint locking pointer in place
#[derive(Debug)]
pub struct LockedPointer {
    pub(super) handle: zwp_locked_pointer_v1::ZwpLockedPointerV1,
    pub(super) region: Option<RegionAttributes>,
    pub(super) pending_region: Option<RegionAttributes>,
    pub(super) lifetime: WEnum<Lifetime>,
    pub(super) cursor_position_hint: Option<Point<f64, Logical>>,
    pub(super) pending_cursor_position_hint: Option<Point<f64, Logical>>,
    pub(super) active: AtomicBool,
}

impl LockedPointer {
    /// Region in which to activate the lock
    pub fn region(&self) -> Option<&RegionAttributes> {
        self.region.as_ref()
    }

    /// Position the client is rendering a cursor, if any
    pub fn cursor_position_hint(&self) -> Option<Point<f64, Logical>> {
        self.cursor_position_hint
    }
}

/// A constraint imposed on the pointer instance
#[derive(Debug)]
pub enum PointerConstraint {
    /// Pointer is confined to a region of the surface
    Confined(ConfinedPointer),
    /// Pointer is locked in place
    Locked(LockedPointer),
}

/// A reference to a pointer constraint that can be activated or deactivated.
///
/// The derefs to `[PointerConstraint]`.
#[derive(Debug)]
pub struct PointerConstraintRef<'a, D: SeatHandler + 'static> {
    pub(super) entry: hash_map::OccupiedEntry<'a, PointerHandle<D>, PointerConstraint>,
}

impl<D: SeatHandler + 'static> ops::Deref for PointerConstraintRef<'_, D> {
    type Target = PointerConstraint;

    fn deref(&self) -> &Self::Target {
        self.entry.get()
    }
}

impl<D: SeatHandler + PointerConstraintsHandler + 'static> PointerConstraintRef<'_, D> {
    /// Send `locked`/`unlocked`
    ///
    /// This is not sent automatically since compositors may have different
    /// policies about when to allow and activate constraints.
    pub fn activate(&self) {
        match self.entry.get() {
            PointerConstraint::Confined(confined) => {
                if !confined.active.swap(true, Ordering::SeqCst) {
                    confined.handle.confined();
                }
            }
            PointerConstraint::Locked(locked) => {
                if !locked.active.swap(true, Ordering::SeqCst) {
                    locked.handle.locked();
                }
            }
        }
    }

    /// Send `unlocked`/`unconfined`
    ///
    /// For oneshot constraints, will destroy the constraint.
    ///
    /// This is sent automatically when the surface loses pointer focus, but
    /// may also be invoked while the surface is focused.
    pub fn deactivate(self) {
        let deactivated = match self.entry.get() {
            PointerConstraint::Confined(confined) => {
                if confined.active.swap(false, Ordering::SeqCst) {
                    confined.handle.unconfined();
                    true
                } else {
                    false
                }
            }
            PointerConstraint::Locked(locked) => {
                if locked.active.swap(false, Ordering::SeqCst) {
                    locked.handle.unlocked();
                    true
                } else {
                    false
                }
            }
        };

        if deactivated && self.lifetime() == WEnum::Value(Lifetime::Oneshot) {
            self.entry.remove_entry();
        }
    }
}

impl PointerConstraint {
    pub(super) fn locked(
        handle: ZwpLockedPointerV1,
        lifetime: WEnum<Lifetime>,
        region: Option<RegionAttributes>,
    ) -> Self {
        Self::Locked(LockedPointer {
            handle,
            region: region.clone(),
            pending_region: region,
            lifetime,
            cursor_position_hint: None,
            pending_cursor_position_hint: None,
            active: AtomicBool::new(false),
        })
    }

    pub(super) fn confined(
        handle: ZwpConfinedPointerV1,
        lifetime: WEnum<Lifetime>,
        region: Option<RegionAttributes>,
    ) -> Self {
        Self::Confined(ConfinedPointer {
            handle,
            region: region.clone(),
            pending_region: region,
            lifetime,
            active: AtomicBool::new(false),
        })
    }

    pub(super) fn id(&self) -> ObjectId {
        match self {
            PointerConstraint::Confined(confined) => confined.handle.id(),
            PointerConstraint::Locked(locked) => locked.handle.id(),
        }
    }

    /// Constraint is active
    pub fn is_active(&self) -> bool {
        match self {
            PointerConstraint::Confined(confined) => &confined.active,
            PointerConstraint::Locked(locked) => &locked.active,
        }
        .load(Ordering::SeqCst)
    }

    /// Region in which to lock or confine the pointer
    pub fn region(&self) -> Option<&RegionAttributes> {
        match self {
            PointerConstraint::Confined(confined) => confined.region(),
            PointerConstraint::Locked(locked) => locked.region(),
        }
    }

    pub(super) fn lifetime(&self) -> WEnum<Lifetime> {
        match self {
            PointerConstraint::Confined(confined) => confined.lifetime,
            PointerConstraint::Locked(locked) => locked.lifetime,
        }
    }

    /// Commits the pending state of the constraint, and returns the cursor position hint if it has changed.
    pub(super) fn commit(&mut self) -> Option<Point<f64, Logical>> {
        match self {
            Self::Confined(confined) => {
                confined.region.clone_from(&confined.pending_region);
                None
            }
            Self::Locked(locked) => {
                locked.region.clone_from(&locked.pending_region);
                locked.pending_cursor_position_hint.take().inspect(|hint| {
                    locked.cursor_position_hint = Some(*hint);
                })
            }
        }
    }
}
