// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the compositor state

use super::*;

#[test]
fn region_attributes_empty() {
    let region = RegionAttributes { rects: vec![] };
    assert!(!region.contains((0, 0)));
}

#[test]
fn region_attributes_add() {
    let region = RegionAttributes {
        rects: vec![(RectangleKind::Add, Rectangle::from_size((10, 10).into()))],
    };

    assert!(region.contains((0, 0)));
}

#[test]
fn region_attributes_add_subtract() {
    let region = RegionAttributes {
        rects: vec![
            (RectangleKind::Add, Rectangle::from_size((10, 10).into())),
            (RectangleKind::Subtract, Rectangle::from_size((5, 5).into())),
        ],
    };

    assert!(!region.contains((0, 0)));
    assert!(region.contains((5, 5)));
}

#[test]
fn region_attributes_add_subtract_add() {
    let region = RegionAttributes {
        rects: vec![
            (RectangleKind::Add, Rectangle::from_size((10, 10).into())),
            (RectangleKind::Subtract, Rectangle::from_size((5, 5).into())),
            (RectangleKind::Add, Rectangle::new((2, 2).into(), (2, 2).into())),
        ],
    };

    assert!(!region.contains((0, 0)));
    assert!(region.contains((5, 5)));
    assert!(region.contains((2, 2)));
}
