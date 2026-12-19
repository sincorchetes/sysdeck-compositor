// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use crate::{
    backend::renderer::utils::RendererSurfaceStateUserData,
    desktop::{PopupManager, utils::*},
    output::{Output, WeakOutput},
    utils::{IsAlive, Logical, Point, Rectangle, Size, user_data::UserDataMap},
    wayland::{
        compositor::{SurfaceData, TraversalAction, with_states, with_surface_tree_downward},
        dmabuf::DmabufFeedback,
        seat::WaylandFocus,
        shell::wlr_layer::{
            Anchor, ExclusiveZone, KeyboardInteractivity, Layer as WlrLayer, LayerSurface as WlrLayerSurface,
            LayerSurfaceCachedState, LayerSurfaceData,
        },
    },
};
use indexmap::IndexSet;
use tracing::{debug_span, trace};
use wayland_protocols::wp::presentation_time::server::wp_presentation_feedback;
use wayland_server::protocol::wl_surface::{self, WlSurface};

use std::{
    borrow::Cow,
    hash::{Hash, Hasher},
    num::Saturating,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use crate::desktop::WindowSurfaceType;

crate::utils::ids::id_gen!(layer_id);

mod arrange;
mod helpers;
mod layer_map;
mod map_types;
mod surface;
mod surface_getters;
mod surface_render;
#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "wayland_frontend"))]
mod wire_tests;

pub(crate) use helpers::*;
pub use map_types::*;
pub use surface::*;
