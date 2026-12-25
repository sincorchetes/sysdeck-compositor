// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use sysdeck_compositor::utils::{Logical, Physical, Point};

fn move_on_screen(_at: Point<i32, Logical>) {}

fn main() {
    let physical: Point<i32, Physical> = Point::new(3, 4);
    move_on_screen(physical);
}
