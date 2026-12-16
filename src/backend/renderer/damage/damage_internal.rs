// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Computing the damage of an output

use super::*;

impl OutputDamageTracker {
    #[allow(clippy::too_many_arguments)]
    #[profiling::function]
    pub(super) fn damage_output_internal<'a, E>(
        &mut self,
        age: usize,
        elements: &'a [E],
        output_scale: Scale<f64>,
        output_transform: Transform,
        output_geo: Rectangle<i32, Physical>,
        clear_color: Option<Color32F>,
        render_elements: &mut Vec<&'a E>,
        with_states: Option<&RenderElementStates>,
    ) -> RenderElementStates
    where
        E: Element,
    {
        self.damage.clear();
        self.opaque_regions.clear();
        self.opaque_regions_index.clear();
        self.element_damage_index.clear();

        let mut element_render_states = RenderElementStates {
            states: HashMap::with_capacity(elements.len()),
        };

        // we have to take the element damage to be able to move it around
        let mut element_damage = std::mem::take(&mut self.element_damage);

        let mut element_visible_area_workhouse = std::mem::take(&mut self.element_visible_area_workhouse);
        let mut render_element_z_index = 0;
        for element in elements.iter() {
            let element_id = element.id();
            let element_loc = element.geometry(output_scale).loc;

            // First test if the element overlaps with the output
            // if not we can skip it
            let element_output_geometry = match element.geometry(output_scale).intersection(output_geo) {
                Some(geo) => geo,
                None => continue,
            };

            // Then test if the element is completely hidden behind opaque regions
            element_visible_area_workhouse.clear();
            element_visible_area_workhouse.push(element_output_geometry);
            element_visible_area_workhouse = Rectangle::subtract_rects_many_in_place(
                element_visible_area_workhouse,
                self.opaque_regions.iter().copied(),
            );
            let element_visible_area = element_visible_area_workhouse
                .iter()
                .fold(0usize, |acc, item| acc + (item.size.w * item.size.h) as usize);

            // No need to draw a completely hidden element
            if element_visible_area == 0 {
                // We allow multiple instance of a single element, so do not
                // override the state if we already have one
                if !element_render_states.states.contains_key(element_id) {
                    element_render_states
                        .states
                        .insert(element_id.clone(), RenderElementState::skipped());
                }
                continue;
            }

            let element_src = element.src();
            let element_geometry = element.geometry(output_scale);
            let element_transform = element.transform();
            let element_alpha = element.alpha();
            let element_last_state = self.last_state.elements.get(element.id());
            let element_is_framebuffer_effect = element.is_framebuffer_effect();

            self.element_damage_index.push(self.damage.len());
            if element_last_state
                .map(|s| {
                    !s.instance_matches(
                        element_src,
                        element_geometry,
                        element_transform,
                        element_alpha,
                        render_element_z_index,
                        element_is_framebuffer_effect,
                    )
                })
                .unwrap_or(true)
            {
                if let Some(intersection) = element_geometry.intersection(output_geo) {
                    self.damage.push(intersection);
                }
                if let Some(state) = element_last_state {
                    self.damage.extend(
                        state
                            .last_instances
                            .iter()
                            .filter_map(|i| i.last_geometry.intersection(output_geo)),
                    );
                }
            } else {
                let element_output_damage = element
                    .damage_since(
                        output_scale,
                        self.last_state.elements.get(element_id).map(|s| s.last_commit),
                    )
                    .into_iter()
                    .map(|mut d| {
                        d.loc += element_loc;
                        d
                    })
                    .filter_map(|geo| geo.intersection(output_geo));
                self.damage.extend(element_output_damage);
            }

            let element_opaque_regions_start_index = self.opaque_regions.len();
            let element_opaque_regions = element
                .opaque_regions(output_scale)
                .into_iter()
                .map(|mut region| {
                    region.loc += element_loc;
                    region
                })
                .filter_map(|geo| geo.intersection(output_geo));
            self.opaque_regions.extend(element_opaque_regions);
            let element_opaque_regions_end_index = self.opaque_regions.len();
            self.opaque_regions_index
                .push(element_opaque_regions_start_index..element_opaque_regions_end_index);

            render_element_z_index += 1;
            render_elements.push(element);

            if let Some(state) = element_render_states.states.get_mut(element_id) {
                if matches!(state.presentation_state, RenderElementPresentationState::Skipped) {
                    *state = RenderElementState::rendered(element_visible_area);
                } else {
                    state.visible_area += element_visible_area;
                }
                if element_is_framebuffer_effect {
                    // if we have multiple instance of the same Id, we need to force a call
                    // to `capture_framebuffer` before both `draw`-calls, as we can't rely on the cache.
                    static WARN_ONCE: Once = Once::new();
                    WARN_ONCE.call_once(|| {
                        warn!("Duplicated FramebufferEffect element. Re-capturing every frame");
                    });
                    state.needs_capture = true;
                }
            } else {
                element_render_states.states.insert(
                    element_id.clone(),
                    RenderElementState::rendered(element_visible_area),
                );
            }
        }
        std::mem::swap(
            &mut self.element_visible_area_workhouse,
            &mut element_visible_area_workhouse,
        );

        let mut force_effect_redraw = false;

        // add the damage for elements gone that are not covered an opaque region
        let mut elements_gone = self
            .last_state
            .elements
            .iter()
            .filter(|(id, _)| {
                element_render_states
                    .states
                    .get(id)
                    .map(|state| state.presentation_state == RenderElementPresentationState::Skipped)
                    .unwrap_or(true)
            })
            .peekable();

        if elements_gone.peek().is_some() {
            force_effect_redraw = true;
        }

        for (_, state) in elements_gone {
            self.damage.extend(
                state
                    .last_instances
                    .iter()
                    .filter_map(|i| i.last_geometry.intersection(output_geo)),
            );
        }

        // damage regions no longer covered by opaque regions
        element_damage.clear();
        element_damage.extend_from_slice(&self.last_state.opaque_regions);
        element_damage =
            Rectangle::subtract_rects_many_in_place(element_damage, self.opaque_regions.iter().copied());
        if element_damage.iter().any(|rect| !rect.is_empty()) {
            force_effect_redraw = true;
        }
        self.damage.extend_from_slice(&element_damage);

        // we no longer need the element damage, return it so that we can
        // re-use its allocation next time
        std::mem::swap(&mut self.element_damage, &mut element_damage);

        if self.last_state.size != Some(output_geo.size)
            || self.last_state.transform != Some(output_transform)
            || self.last_state.clear_color != clear_color
        {
            // The output geometry or transform changed, so just damage everything
            trace!(
                previous_geometry = ?self.last_state.size,
                current_geometry = ?output_geo.size,
                previous_transform = ?self.last_state.transform,
                current_transform = ?output_transform,
                previous_clear_color = ?self.last_state.clear_color,
                current_clear_color = ?clear_color,
                "Output geometry, transform or clear color changed, damaging whole output geometry");
            self.damage.clear();
            self.damage.push(output_geo);
            force_effect_redraw = true;
        }

        // for backdrop elements check if anything below them changed and add full-damage, if it did.
        for (z_index, element) in render_elements
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, e)| e.is_framebuffer_effect())
        {
            let damage_index = if force_effect_redraw {
                0
            } else {
                self.element_damage_index[z_index]
            };
            let opaque_regions_index = if force_effect_redraw {
                self.opaque_regions.len()
            } else {
                self.opaque_regions_index[z_index].start
            };
            let element_geometry = element.geometry(output_scale);
            // SAFETY: render_elements only contains elements overlapping with the output geometry
            let intersection = element_geometry.intersection(output_geo).unwrap();
            let element_state = element_render_states.states.get_mut(element.id()).unwrap();
            let with_element_state = with_states
                .as_ref()
                .and_then(|states| states.states.get(element.id()));

            if element_state.needs_capture
                || with_element_state.is_some_and(|state| state.needs_capture)
                || self
                    .damage
                    .iter()
                    .skip(damage_index)
                    .any(|d| d.overlaps(intersection))
            {
                element_state.needs_capture = true;
                self.damage.push(intersection);
                // also drop all opaque regions on top, so they don't block re-drawing below the blur element
                for region in self.opaque_regions.iter_mut().take(opaque_regions_index) {
                    // we want to leave `self.opaque_regions_index` intact,
                    // fixing it up would be very involved, so lets do the next best thing
                    // and keep at least part of the opaque region, if possible.
                    *region = Rectangle::subtract_rect(*region, intersection)
                        .into_iter()
                        .next()
                        .unwrap_or_default();
                }
            }
        }

        // That is all completely new damage, which we need to store for subsequent renders
        let mut new_damage = self.damage.clone();
        new_damage.shrink_to_fit();

        // We now add old damage states, if we have an age value
        if age > 0 && self.last_state.old_damage.len() >= age {
            trace!("age of {} recent enough, using old damage", age);
            // We do not need even older states anymore
            self.last_state.old_damage.truncate(age);
            self.damage
                .extend(self.last_state.old_damage.iter().take(age - 1).flatten().copied());
        } else {
            trace!(
                "no old damage available, re-render everything. age: {} old_damage len: {}",
                age,
                self.last_state.old_damage.len(),
            );
            // we still truncate the old damage to prevent growing
            // indefinitely in case we are continuously called with
            // an age of 0
            self.last_state.old_damage.truncate(MAX_AGE);
            // just damage everything, if we have no damage
            self.damage.clear();
            self.damage.push(output_geo);
        };

        // Optimize the damage for rendering

        // Clamp all rectangles to the bounds removing the ones without intersection.
        self.damage.retain_mut(|rect| {
            if let Some(intersected) = rect.intersection(output_geo) {
                *rect = intersected;
                true
            } else {
                false
            }
        });

        self.damage_shaper.shape_damage(&mut self.damage);

        if self.damage.is_empty() {
            trace!("nothing damaged, exiting early");
            return element_render_states;
        }

        let mut new_elements_state = std::mem::take(&mut self.last_state.elements);
        new_elements_state.clear();
        new_elements_state.reserve(render_elements.len());
        let new_elements_state =
            render_elements
                .iter()
                .enumerate()
                .fold(new_elements_state, |mut map, (z_index, elem)| {
                    let id = elem.id();
                    let elem_src = elem.src();
                    let elem_alpha = elem.alpha();
                    let elem_geometry = elem.geometry(output_scale);
                    let elem_transform = elem.transform();
                    let element_is_framebuffer_effect = elem.is_framebuffer_effect();

                    if let Some(state) = map.get_mut(id) {
                        state.last_instances.push(ElementInstanceState {
                            last_src: elem_src,
                            last_geometry: elem_geometry,
                            last_transform: elem_transform,
                            last_alpha: elem_alpha,
                            last_z_index: z_index,
                            last_is_framebuffer_effect: element_is_framebuffer_effect,
                        });
                    } else {
                        let current_commit = elem.current_commit();
                        map.insert(
                            id.clone(),
                            ElementState {
                                last_commit: current_commit,
                                last_instances: smallvec![ElementInstanceState {
                                    last_src: elem_src,
                                    last_geometry: elem_geometry,
                                    last_transform: elem_transform,
                                    last_alpha: elem_alpha,
                                    last_z_index: z_index,
                                    last_is_framebuffer_effect: element_is_framebuffer_effect,
                                }],
                            },
                        );
                    }

                    map
                });

        self.last_state
            .effects_cache
            .retain(|id, _| new_elements_state.contains_key(id));
        self.last_state.size = Some(output_geo.size);
        self.last_state.transform = Some(output_transform);
        self.last_state.elements = new_elements_state;
        self.last_state.old_damage.push_front(new_damage);
        self.last_state.opaque_regions.clear();
        self.last_state
            .opaque_regions
            .extend(self.opaque_regions.iter().copied());
        self.last_state.opaque_regions.shrink_to_fit();
        self.last_state.clear_color = clear_color;

        element_render_states
    }
}
