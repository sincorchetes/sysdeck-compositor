// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use sysdeck_compositor::utils::{Logical, Physical, Size};

fn main() {
    let physical: Size<i32, Physical> = Size::new(800, 600);
    let _logical: Size<i32, Logical> = physical;
}
