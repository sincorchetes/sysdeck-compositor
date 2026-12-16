// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Forwards the internal arms of `render_elements!` to the macro that implements them

#[macro_export]
#[doc(hidden)]
macro_rules! render_elements_internal {
    (@enum $($tail:tt)*) => {
        $crate::render_elements_internal_enum!(@enum $($tail)*);
    };
    (@call $($tail:tt)*) => {
        $crate::render_elements_internal_call_body!(@call $($tail)*)
    };
    (@body $($tail:tt)*) => {
        $crate::render_elements_internal_call_body!(@body $($tail)*);
    };
    (@draw $($tail:tt)*) => {
        $crate::render_elements_internal_draw!(@draw $($tail)*);
    };
    (@impl $($tail:tt)*) => {
        $crate::render_elements_internal_impl!(@impl $($tail)*);
    };
    (@from $($tail:tt)*) => {
        $crate::render_elements_internal_from!(@from $($tail)*);
    };
}
