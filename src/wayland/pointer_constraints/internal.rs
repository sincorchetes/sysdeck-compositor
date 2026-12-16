// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Adding, removing and querying the constraints of a surface

use super::*;

pub(super) fn commit_hook<D: SeatHandler + PointerConstraintsHandler + 'static>(
    state: &mut D,
    _dh: &DisplayHandle,
    surface: &WlSurface,
) {
    // `with_constraint_data` locks the pointer constraints,
    // so we collect the hints first into a Vec, then release the mutex
    // and only once the mutex is released, we call the handler method.
    //
    // This is to avoid deadlocks when the handler method might try to access the constraints again.
    // It's not a hypothetical, it bit me while implementing the position hint functionality.
    let position_hints = with_constraint_data::<D, _, _>(surface, |data| {
        let data = data.unwrap();
        data.constraints
            .iter_mut()
            .filter_map(|(pointer, constraint)| constraint.commit().map(|hint| (pointer.clone(), hint)))
            .collect::<Vec<_>>()
    });

    for (pointer, hint) in position_hints {
        state.cursor_position_hint(surface, &pointer, hint);
    }
}

/// Get `PointerConstraintData` associated with a surface, if any.
pub(super) fn with_constraint_data<
    D: SeatHandler + 'static,
    T,
    F: FnOnce(Option<&mut PointerConstraintData<D>>) -> T,
>(
    surface: &WlSurface,
    f: F,
) -> T {
    compositor::with_states(surface, |states| {
        let data = states.data_map.get::<Mutex<PointerConstraintData<D>>>();
        if let Some(data) = data {
            f(Some(&mut data.lock().unwrap()))
        } else {
            f(None)
        }
    })
}

/// Access the constraint for `(surface, pointer)` only when it matches `constraint_id`.
pub(super) fn with_matching_constraint<
    D: SeatHandler + 'static,
    T,
    F: FnOnce(hash_map::OccupiedEntry<'_, PointerHandle<D>, PointerConstraint>) -> T,
>(
    surface: &WlSurface,
    pointer: &PointerHandle<D>,
    constraint_id: &ObjectId,
    f: F,
) -> Option<T> {
    with_constraint_data::<D, _, _>(surface, |data| match data?.constraints.entry(pointer.clone()) {
        hash_map::Entry::Occupied(entry) if entry.get().id() == *constraint_id => Some(f(entry)),
        _ => None,
    })
}

pub(super) fn set_region<D: SeatHandler + 'static>(
    surface: &WlSurface,
    pointer: &PointerHandle<D>,
    id: &ObjectId,
    region: Option<&WlRegion>,
) {
    with_matching_constraint(surface, pointer, id, |entry| {
        let pending = match entry.into_mut() {
            PointerConstraint::Confined(c) => &mut c.pending_region,
            PointerConstraint::Locked(c) => &mut c.pending_region,
        };
        *pending = region.map(compositor::get_region_attributes);
    });
}

pub(super) fn set_cursor_position_hint<D: SeatHandler + 'static>(
    surface: &WlSurface,
    pointer: &PointerHandle<D>,
    id: &ObjectId,
    hint: Point<f64, Logical>,
) {
    with_matching_constraint(surface, pointer, id, |entry| {
        if let PointerConstraint::Locked(locked) = entry.into_mut() {
            locked.pending_cursor_position_hint = Some(hint);
        }
    });
}

/// Add constraint for surface, or raise protocol error if one exists.
pub(super) fn add_constraint<D: SeatHandler + PointerConstraintsHandler + 'static>(
    state: &mut D,
    pointer_constraints: &ZwpPointerConstraintsV1,
    surface: &WlSurface,
    pointer: &PointerHandle<D>,
    constraint: PointerConstraint,
) {
    let mut data_added = false;
    let mut inserted = false;
    compositor::with_states(surface, |states| {
        data_added = states.data_map.insert_if_missing_threadsafe(|| {
            Mutex::new(PointerConstraintData::<D> {
                constraints: HashMap::new(),
            })
        });
        let data = states.data_map.get::<Mutex<PointerConstraintData<D>>>().unwrap();
        let mut data = data.lock().unwrap();

        if !data.constraints.contains_key(pointer) {
            data.constraints.insert(pointer.clone(), constraint);
            inserted = true;
        }
    });

    if data_added {
        compositor::add_post_commit_hook(surface, commit_hook::<D>);
    }

    if inserted {
        state.new_constraint(surface, pointer);
    } else {
        pointer_constraints.post_error(
            zwp_pointer_constraints_v1::Error::AlreadyConstrained,
            "pointer constraint already exists for surface and seat",
        );
    }
}

pub(super) fn remove_constraint<D: SeatHandler + PointerConstraintsHandler + 'static>(
    state: &mut D,
    surface: &WlSurface,
    pointer: &PointerHandle<D>,
    constraint_id: &ObjectId,
) {
    if let Some(constraint) =
        with_matching_constraint(surface, pointer, constraint_id, |entry| entry.remove())
    {
        state.remove_constraint(surface, pointer, ConstraintRemove::Destroyed(constraint));
    }
}
