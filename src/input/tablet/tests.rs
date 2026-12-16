// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the tablet seat

use super::WeakTabletSeat;
use crate::wayland::test_support::TestState;

#[test]
fn dangling_tablet_seat_is_not_alive_and_does_not_upgrade() {
    let weak = WeakTabletSeat::<TestState>::dangling();
    assert!(!weak.is_alive());
    assert!(weak.upgrade().is_none());
}
