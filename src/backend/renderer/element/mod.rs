// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Common base for elements that can be drawn by a [`Renderer`]
//!
//! A [`RenderElement`] defines what should be [`draw`](RenderElement::draw)n where.
//! Additionally it provides the foundation for effective damage tracked rendering
//! by allowing to query for damage between two [`CommitCounter`]s.
//!
//! For specialized renderers it can optionally provide access to the [`UnderlyingStorage`]
//! of the element.
//!
//! Out of the box smithay provides the following elements
//! - [`memory`] - Memory based render element
//! - [`texture`] - Texture based render element
//! - [`surface`] - Wayland surface render element
//! - [`solid`] - Solid color render element
//!
//! The [`render_elements!`] macro provides an easy way to aggregate multiple different [RenderElement]s
//! into a single enum.
//!
//! See the [`damage`](crate::backend::renderer::damage) module for more information on
//! damage tracking.

use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

#[cfg(feature = "wayland_frontend")]
use wayland_server::{Resource, backend::ObjectId};

use crate::{
    output::{Output, WeakOutput},
    utils::{Buffer as BufferCoords, Physical, Point, Rectangle, Scale, Transform, user_data::UserDataMap},
};

#[cfg(feature = "wayland_frontend")]
use super::utils::Buffer;
use super::{
    Color32F, Renderer,
    utils::{CommitCounter, DamageSet, OpaqueRegions},
};

pub mod memory;
pub mod solid;
#[cfg(feature = "wayland_frontend")]
pub mod surface;
pub mod texture;
pub mod utils;

crate::utils::ids::id_gen!(external_id);

mod aggregate;
mod id;
mod macro_call_body;
mod macro_dispatch;
mod macro_draw;
mod macro_enum;
mod macro_from;
mod macro_impl;
mod namespaced;
mod reference_impls;
mod state;
mod traits;
mod wrap;

pub use crate::render_elements;
pub use id::{Id, WeakId};
pub use namespaced::NamespacedElement;
pub use state::*;
pub use traits::*;
pub use wrap::Wrap;

#[cfg(all(test, feature = "renderer_gl"))]
#[allow(dead_code)]
mod tests;
