// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The space: the elements it stacks, the outputs it maps and what it answers about them
//!
//! The elements are doubles that remember what the space asked of them.

use std::{cell::RefCell, rc::Rc};

use super::*;
use crate::output::{Mode, PhysicalProperties, Subpixel};

mod elements;
mod outputs;
mod queries;
mod render;
mod render_output;
mod traits;

#[derive(Debug)]
pub(super) struct ItemData {
    pub(super) name: &'static str,
    pub(super) geometry: Rectangle<i32, Logical>,
    pub(super) bbox: Rectangle<i32, Logical>,
    pub(super) z: u8,
    pub(super) alive: RefCell<bool>,
    /// The part of the element, from its own origin, that takes input
    pub(super) input: Rectangle<f64, Logical>,
    pub(super) log: RefCell<Vec<String>>,
}

/// An element that remembers its calls; it is the same as another only if it is the same one
#[derive(Clone, Debug)]
pub(super) struct Item(pub(super) Rc<ItemData>);

impl PartialEq for Item {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl IsAlive for Item {
    fn alive(&self) -> bool {
        *self.0.alive.borrow()
    }
}

impl SpaceElement for Item {
    fn geometry(&self) -> Rectangle<i32, Logical> {
        self.0.geometry
    }

    fn bbox(&self) -> Rectangle<i32, Logical> {
        self.0.bbox
    }

    fn is_in_input_region(&self, point: &Point<f64, Logical>) -> bool {
        self.0.input.contains(*point)
    }

    fn z_index(&self) -> u8 {
        self.0.z
    }

    fn set_activate(&self, activated: bool) {
        self.0.log.borrow_mut().push(format!("activate {activated}"));
    }

    fn output_enter(&self, output: &Output, overlap: Rectangle<i32, Logical>) {
        self.0.log.borrow_mut().push(format!(
            "enter {} {},{} {}x{}",
            output.name(),
            overlap.loc.x,
            overlap.loc.y,
            overlap.size.w,
            overlap.size.h
        ));
    }

    fn output_leave(&self, output: &Output) {
        self.0.log.borrow_mut().push(format!("leave {}", output.name()));
    }

    fn refresh(&self) {
        self.0.log.borrow_mut().push("refresh".to_owned());
    }
}

impl Item {
    /// An element of `width` by `height` whose box and geometry are the same and start at its origin
    pub(super) fn new(name: &'static str, width: i32, height: i32) -> Self {
        let rect = Rectangle::new((0, 0).into(), (width, height).into());
        Self(Rc::new(ItemData {
            name,
            geometry: rect,
            bbox: rect,
            z: RenderZindex::Shell as u8,
            alive: RefCell::new(true),
            input: rect.to_f64(),
            log: RefCell::new(Vec::new()),
        }))
    }

    /// The same, with its own geometry, box and z index
    pub(super) fn shaped(
        name: &'static str,
        geometry: Rectangle<i32, Logical>,
        bbox: Rectangle<i32, Logical>,
        z: u8,
    ) -> Self {
        Self(Rc::new(ItemData {
            name,
            geometry,
            bbox,
            z,
            alive: RefCell::new(true),
            input: bbox.to_f64(),
            log: RefCell::new(Vec::new()),
        }))
    }

    pub(super) fn kill(&self) {
        *self.0.alive.borrow_mut() = false;
    }

    /// What the space asked of the element since the last call
    pub(super) fn calls(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.log.borrow_mut())
    }
}

pub(super) fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

/// An output of 1920 by 1080 pixels at scale 1, named `name`
pub(super) fn output(name: &str) -> Output {
    let output = Output::new(
        name.to_owned(),
        PhysicalProperties {
            size: (200, 150).into(),
            subpixel: Subpixel::Unknown,
            make: "test".into(),
            model: "test".into(),
            serial_number: "0".into(),
        },
    );
    output.change_current_state(
        Some(Mode {
            size: (1920, 1080).into(),
            refresh: 60000,
        }),
        Some(Transform::Normal),
        Some(crate::output::Scale::Integer(1)),
        None,
    );
    output
}

/// The order the elements of the space are stacked in, back to front
pub(super) fn order(space: &Space<Item>) -> Vec<&'static str> {
    space.elements().map(|item| item.0.name).collect()
}
