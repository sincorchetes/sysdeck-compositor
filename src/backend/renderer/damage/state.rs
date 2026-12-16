// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The state that the damage tracker keeps of elements and renderers

use super::*;

pub(super) const MAX_AGE: usize = 4;

#[derive(Debug, Clone, Copy)]
pub(super) struct ElementInstanceState {
    pub(super) last_src: Rectangle<f64, BufferCoords>,
    pub(super) last_geometry: Rectangle<i32, Physical>,
    pub(super) last_transform: Transform,
    pub(super) last_alpha: f32,
    pub(super) last_z_index: usize,
    pub(super) last_is_framebuffer_effect: bool,
}

impl ElementInstanceState {
    #[inline]
    pub(super) fn matches(
        &self,
        src: Rectangle<f64, BufferCoords>,
        geometry: Rectangle<i32, Physical>,
        transform: Transform,
        alpha: f32,
        z_index: usize,
        is_framebuffer_effect: bool,
    ) -> bool {
        self.last_src == src
            && self.last_geometry == geometry
            && self.last_transform == transform
            && self.last_alpha == alpha
            && self.last_z_index == z_index
            && self.last_is_framebuffer_effect == is_framebuffer_effect
    }
}

#[derive(Debug, Clone)]
pub(super) struct ElementState {
    pub(super) last_commit: CommitCounter,
    pub(super) last_instances: SmallVec<[ElementInstanceState; 1]>,
}

impl ElementState {
    #[inline]
    pub(super) fn instance_matches(
        &self,
        src: Rectangle<f64, BufferCoords>,
        geometry: Rectangle<i32, Physical>,
        transform: Transform,
        alpha: f32,
        z_index: usize,
        is_framebuffer_effect: bool,
    ) -> bool {
        self.last_instances
            .iter()
            .any(|instance| instance.matches(src, geometry, transform, alpha, z_index, is_framebuffer_effect))
    }
}

#[derive(Debug, Default)]
pub(super) struct RendererState {
    pub(super) transform: Option<Transform>,
    pub(super) size: Option<Size<i32, Physical>>,
    pub(super) elements: IndexMap<Id, ElementState>,
    pub(super) effects_cache: HashMap<Id, UserDataMap>,
    pub(super) old_damage: VecDeque<Vec<Rectangle<i32, Physical>>>,
    pub(super) opaque_regions: Vec<Rectangle<i32, Physical>>,
    pub(super) clear_color: Option<Color32F>,
}

/// Damage tracker for a single output
#[derive(Debug)]
pub struct OutputDamageTracker {
    pub(super) mode: OutputModeSource,
    pub(super) last_state: RendererState,
    pub(super) damage_shaper: DamageShaper,
    pub(super) damage: Vec<Rectangle<i32, Physical>>,
    pub(super) element_damage: Vec<Rectangle<i32, Physical>>,
    pub(super) opaque_regions: Vec<Rectangle<i32, Physical>>,
    pub(super) opaque_regions_index: Vec<Range<usize>>,
    pub(super) element_damage_index: Vec<usize>,
    pub(super) element_opaque_regions: Vec<Rectangle<i32, Physical>>,
    pub(super) element_visible_area_workhouse: Vec<Rectangle<i32, Physical>>,
    pub(super) span: tracing::Span,
}
