// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Ancestry, parents, children and reordering of the subsurfaces

use super::*;

impl PrivateSurfaceData {
    /// Checks if the first surface is an ancestor of the second
    pub fn is_ancestor(a: &WlSurface, b: &WlSurface) -> bool {
        let b_guard = Self::lock_user_data(b);
        if let Some(ref parent) = b_guard.parent {
            if parent.id() == a.id() {
                true
            } else {
                let parent = parent.clone();
                std::mem::drop(b_guard);
                Self::is_ancestor(a, &parent)
            }
        } else {
            false
        }
    }

    /// How many surfaces are above this one in its tree
    pub(super) fn ancestors_of(surface: &WlSurface) -> usize {
        let mut count = 0;
        let mut current = Self::get_parent(surface);
        while let Some(parent) = current {
            count += 1;
            // a loop cannot be made (see `set_parent`), but never trust it with an endless walk
            if count > MAX_SUBSURFACE_DEPTH {
                break;
            }
            current = Self::get_parent(&parent);
        }
        count
    }

    /// How many levels of subsurfaces are under this surface (0 for one without subsurfaces)
    pub(super) fn levels_below(surface: &WlSurface) -> usize {
        let mut deepest = 0;
        let mut pending = vec![(surface.clone(), 0usize)];
        while let Some((current, level)) = pending.pop() {
            deepest = deepest.max(level);
            pending.extend(
                Self::get_children(&current)
                    .into_iter()
                    .map(|child| (child, level + 1)),
            );
        }
        deepest
    }

    /// Sets the parent of a surface
    ///
    /// if this surface already has a role, does nothing and fails, otherwise
    /// its role is now to be a subsurface
    pub fn set_parent(child: &WlSurface, parent: &WlSurface) -> Result<(), SetParentError> {
        // debug_assert!(child.as_ref().is_alive());
        // debug_assert!(parent.as_ref().is_alive());

        // ensure the child is not the parent itself or its ancestor
        if child == parent || Self::is_ancestor(child, parent) {
            return Err(SetParentError::AlreadyHasRole);
        }

        // change child's parent
        {
            let child_guard = Self::lock_user_data(child);
            // if surface already has a role, it cannot become a subsurface
            if child_guard.public_data.role.is_some() && child_guard.public_data.role != Some(SUBSURFACE_ROLE)
            {
                return Err(SetParentError::AlreadyHasRole);
            }
            // ensure the child doesn't have a parent already set by a previous
            // wl_subcompositor.get_subsurface request
            if child_guard.parent.is_some() {
                return Err(SetParentError::AlreadyHasRole);
            }
            drop(child_guard);

            // the tree after the change (the ancestors of the parent, the parent, and everything under
            // the child) must stay within what the recursive walks over it can take
            if Self::ancestors_of(parent) + 1 + Self::levels_below(child) > MAX_SUBSURFACE_DEPTH {
                return Err(SetParentError::TooDeep);
            }
            let mut child_guard = Self::lock_user_data(child);
            child_guard.public_data.role = Some(SUBSURFACE_ROLE);
            child_guard.parent = Some(parent.clone());
        }
        // register child to new parent
        Self::lock_user_data(parent).children.push(child.clone());

        Ok(())
    }

    /// Remove a pre-existing parent of this child
    ///
    /// Does nothing if it has no parent
    pub fn unset_parent(child: &WlSurface) {
        let old_parent = Self::lock_user_data(child).parent.take();
        // unregister from our parent
        if let Some(old_parent) = old_parent {
            Self::lock_user_data(&old_parent)
                .children
                .retain(|c| c.id() != child.id());
        }
    }

    /// Retrieve the parent surface (if any) of this surface
    pub fn get_parent(child: &WlSurface) -> Option<WlSurface> {
        Self::lock_user_data(child).parent.clone()
    }

    /// Retrieve the children surface (if any) of this surface
    pub fn get_children(parent: &WlSurface) -> Vec<WlSurface> {
        Self::lock_user_data(parent)
            .children
            .iter()
            .filter(|s| s.id() != parent.id())
            .cloned()
            .collect()
    }

    /// Reorders a surface relative to one of its sibling
    ///
    /// Fails if `relative_to` is not a sibling or parent of `surface`.
    pub fn reorder(surface: &WlSurface, to: Location, relative_to: &WlSurface) -> Result<(), ()> {
        // ensure the surface is not placed relative to itself
        if surface == relative_to {
            return Err(());
        }

        let parent = Self::get_parent(surface).ok_or(())?;

        fn index_of(surface: &WlSurface, slice: &[WlSurface]) -> Option<usize> {
            for (i, s) in slice.iter().enumerate() {
                if s.id() == surface.id() {
                    return Some(i);
                }
            }
            None
        }

        let mut parent_guard = Self::lock_user_data(&parent);
        let my_index = index_of(surface, &parent_guard.children).ok_or(())?;
        let mut other_index = match index_of(relative_to, &parent_guard.children) {
            Some(idx) => idx,
            None => return Err(()),
        };
        let me = parent_guard.children.remove(my_index);
        if my_index < other_index {
            other_index -= 1;
        }
        let new_index = match to {
            Location::Before => other_index,
            Location::After => other_index + 1,
        };
        parent_guard.children.insert(new_index, me);

        Ok(())
    }
}
