// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn a_popup_inside_the_target_stays_where_it_is() {
    let all = Adjust::all();

    assert_eq!(geometry((10, 20), (30, 40), all), rect((10, 20), (30, 40)));
}

#[test]
fn a_popup_outside_stays_where_it_is_when_no_adjustment_is_allowed() {
    let none = Adjust::empty();

    assert_eq!(geometry((-10, 90), (30, 40), none), rect((-10, 90), (30, 40)));
}

#[test]
fn a_popup_touching_the_edges_is_not_constrained() {
    let all = Adjust::all();

    assert_eq!(geometry((0, 0), (100, 100), all), rect((0, 0), (100, 100)));
}
