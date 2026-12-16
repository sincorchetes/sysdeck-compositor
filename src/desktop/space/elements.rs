// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Mapping, raising, lowering and unmapping the elements of a space

use super::*;

impl<E: SpaceElement + PartialEq> Space<E> {
    /// Gets the id of this space
    pub fn id(&self) -> usize {
        self.id
    }

    /// Map a [`SpaceElement`] and move it to top of the stack
    ///
    /// This can safely be called on an already mapped window
    /// to update its location inside the space.
    ///
    /// If activate is true it will set the new windows state
    /// to be activate and removes that state from every
    /// other mapped window.
    pub fn map_element<P>(&mut self, element: E, location: P, activate: bool)
    where
        P: Into<Point<i32, Logical>>,
    {
        let inner = self.create_inner_element(element, location);
        self.insert_elem(self.elements.len(), inner, activate);
    }

    /// Map a [`SpaceElement`] above `reference_element` in the stack
    ///
    /// This can safely be called on an already mapped window
    /// to update its location inside the space.
    ///
    /// This function does nothing if `reference_element` is not mapped.
    ///
    /// Both elements must have the same z-index, otherwise they will not be placed together.
    ///
    /// If activate is true it will set the new windows state
    /// to be activate and removes that state from every
    /// other mapped window.
    pub fn map_element_above<P>(&mut self, element: E, location: P, reference_element: &E, activate: bool)
    where
        P: Into<Point<i32, Logical>>,
    {
        if let Some(reference_pos) = self
            .elements
            .iter()
            .position(|inner| &inner.element == reference_element)
        {
            let (inner, index) =
                if let Some(pos) = self.elements.iter().position(|inner| inner.element == element) {
                    let mut inner = self.elements.remove(pos);
                    inner.location = location.into();
                    let index = if pos > reference_pos {
                        reference_pos + 1
                    } else {
                        reference_pos
                    };
                    (inner, index)
                } else {
                    (self.create_inner_element(element, location), reference_pos + 1)
                };

            self.insert_elem(index, inner, activate);
        }
    }

    pub(super) fn create_inner_element<P>(&mut self, element: E, location: P) -> InnerElement<E>
    where
        P: Into<Point<i32, Logical>>,
    {
        #[allow(clippy::mutable_key_type)]
        let outputs = if let Some(pos) = self.elements.iter().position(|inner| inner.element == element) {
            self.elements.remove(pos).outputs
        } else {
            HashMap::new()
        };

        InnerElement {
            element,
            location: location.into(),
            outputs,
        }
    }

    /// Moves an already mapped [`SpaceElement`] to top of the stack
    ///
    /// This function does nothing for unmapped windows.
    ///
    /// If activate is true it will set the new windows state
    /// to be activate and removes that state from every
    /// other mapped window.
    pub fn raise_element(&mut self, element: &E, activate: bool) {
        if let Some(pos) = self.elements.iter().position(|inner| &inner.element == element) {
            let inner = self.elements.remove(pos);
            self.insert_elem(self.elements.len(), inner, activate);
        }
    }

    /// Moves an already-mapped [`SpaceElement`] to be above `reference_element`
    ///
    /// This function does nothing if one or both windows are unmapped.
    ///
    /// Both elements must have the same z-index, otherwise they will not be placed together.
    ///
    /// If activate is true it will set the new windows state
    /// to be activate and removes that state from every
    /// other mapped window.
    pub fn raise_element_above(&mut self, element: &E, reference_element: &E, activate: bool) {
        if let Some(pos) = self.elements.iter().position(|inner| &inner.element == element) {
            if let Some(reference_pos) = self
                .elements
                .iter()
                .position(|inner| &inner.element == reference_element)
            {
                let index = if pos > reference_pos {
                    reference_pos + 1
                } else {
                    reference_pos
                };

                let inner = self.elements.remove(pos);
                self.insert_elem(index, inner, activate);
            }
        }
    }

    /// Moves an already mapped [`SpaceElement`] to the bottom of the stack
    ///
    /// This function does nothing for unmapped windows.
    pub fn lower_element(&mut self, element: &E) {
        if let Some(pos) = self.elements.iter().position(|inner| &inner.element == element) {
            let inner = self.elements.remove(pos);
            self.insert_elem(0, inner, false);
        }
    }

    pub(super) fn insert_elem(&mut self, index: usize, elem: InnerElement<E>, activate: bool) {
        if activate {
            elem.element.set_activate(true);
            for e in self.elements.iter() {
                e.element.set_activate(false);
            }
        }

        self.elements.insert(index, elem);
        self.elements.sort_by_key(|e1| e1.element.z_index());
    }

    /// Changes the location of an already-mapped [`SpaceElement`] in this space
    ///
    /// This function does nothing for unmapped windows.
    ///
    /// The element's stacing order and active state are not changed.
    pub fn relocate_element<P>(&mut self, element: &E, location: P)
    where
        P: Into<Point<i32, Logical>>,
    {
        if let Some(inner) = self.elements.iter_mut().find(|inner| &inner.element == element) {
            inner.location = location.into();
        }
    }

    /// Unmap a [`SpaceElement`] from this space.
    ///
    /// This function does nothing for already unmapped windows
    pub fn unmap_elem(&mut self, element: &E) {
        if let Some(pos) = self.elements.iter().position(|inner| &inner.element == element) {
            let elem = self.elements.remove(pos);
            for output in elem.outputs.keys() {
                elem.element.output_leave(output);
            }
        }
    }
}
