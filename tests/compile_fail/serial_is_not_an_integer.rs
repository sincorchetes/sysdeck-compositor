// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use sysdeck_compositor::utils::SERIAL_COUNTER;

fn main() {
    let serial = SERIAL_COUNTER.next_serial();
    let _plain: u32 = serial;
}
