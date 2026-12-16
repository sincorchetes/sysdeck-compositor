// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use crate::utils::{
    Buffer, Logical, Physical, Point, Raw, Rectangle, Scale, Serial, SerialCounter, Size, Transform,
};
use static_assertions::{assert_impl_all, const_assert_eq};
use std::mem::size_of;

assert_impl_all!(Serial: Copy, Send, Sync, Eq, std::hash::Hash);
assert_impl_all!(SerialCounter: Send, Sync);
assert_impl_all!(Transform: Copy, Send, Sync, Eq, Default, std::hash::Hash);
assert_impl_all!(Scale<f64>: Copy, Send, Sync, PartialEq);
assert_impl_all!(Scale<i32>: Copy, Send, Sync, Eq);

macro_rules! geometry_is_plain_data {
    ($($kind:ty),*) => {$(
        assert_impl_all!(Point<i32, $kind>: Copy, Send, Sync, Eq, Default);
        assert_impl_all!(Size<i32, $kind>: Copy, Send, Sync, Eq, Default);
        assert_impl_all!(Rectangle<i32, $kind>: Copy, Send, Sync, Eq, Default);
        assert_impl_all!(Point<f64, $kind>: Copy, Send, Sync, PartialEq);
        assert_impl_all!(Size<f64, $kind>: Copy, Send, Sync, PartialEq);
        assert_impl_all!(Rectangle<f64, $kind>: Copy, Send, Sync, PartialEq);
        const_assert_eq!(size_of::<Point<i32, $kind>>(), 2 * size_of::<i32>());
        const_assert_eq!(size_of::<Size<i32, $kind>>(), 2 * size_of::<i32>());
        const_assert_eq!(size_of::<Rectangle<i32, $kind>>(), 4 * size_of::<i32>());
        const_assert_eq!(size_of::<Point<f64, $kind>>(), 2 * size_of::<f64>());
        const_assert_eq!(size_of::<Rectangle<f64, $kind>>(), 4 * size_of::<f64>());
    )*};
}

geometry_is_plain_data!(Logical, Physical, Raw, Buffer);

const_assert_eq!(size_of::<Serial>(), size_of::<u32>());
