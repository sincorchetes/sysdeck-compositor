// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Utilities and helpers around the `Element` trait.

use crate::{
    backend::renderer::{
        Renderer,
        element::{AsRenderElements, Element, Id, Kind, RenderElement, UnderlyingStorage},
        utils::{DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Point, Rectangle, Scale, user_data::UserDataMap},
};

mod constrain;
mod crop;
mod relocate;
mod rescale;
#[cfg(test)]
mod test_probe;

pub use constrain::*;
pub use crop::*;
pub use relocate::*;
pub use rescale::*;
