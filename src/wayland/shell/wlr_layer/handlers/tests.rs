// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use super::size_from_wire;

#[test]
fn size_that_fits_is_kept() {
    assert_eq!(size_from_wire(0, 1080), Some((0, 1080).into()));
    assert_eq!(size_from_wire(i32::MAX as u32, 1), Some((i32::MAX, 1).into()));
}

#[test]
fn size_with_a_side_above_i32_max_is_refused() {
    assert_eq!(size_from_wire(1 << 31, 10), None);
    assert_eq!(size_from_wire(10, u32::MAX), None);
}
