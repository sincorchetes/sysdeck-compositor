// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Arranging the layers of an output

use super::*;

impl LayerMap {
    /// Force re-arranging the layer surfaces, e.g. when the output size changes.
    ///
    /// Note: Mapping or unmapping a layer surface will automatically cause a re-arrangement.
    ///
    /// Return whenever any position or size changes of existing surfaces were necessary.
    pub fn arrange(&mut self) -> bool {
        let mut changed = false;
        if let Some(output) = self.output() {
            let span = debug_span!("layer_map", output = output.name());
            let _guard = span.enter();

            let output_rect = Rectangle::from_size(
                output
                    .current_mode()
                    .map(|mode| {
                        let logical_size = mode
                            .size
                            .to_f64()
                            .to_logical(output.current_scale().fractional_scale())
                            .to_i32_round();
                        output.current_transform().transform_size(logical_size)
                    })
                    .unwrap_or_else(|| (0, 0).into()),
            );
            let zone = output_rect;
            let mut zone: Rectangle<_, Logical> = Rectangle::new(
                Point::new(Saturating(zone.loc.x), Saturating(zone.loc.y)),
                Size::new(Saturating(zone.size.w), Saturating(zone.size.h)),
            );
            trace!("Arranging layers into {:?}", output_rect.size);

            // like wlroots, the exclusive surfaces of the topmost layer claim their zone first
            let mut exclusive_surfaces = self
                .layers
                .iter()
                .filter(|l| matches!(l.effective_exclusive_zone(), ExclusiveZone::Exclusive(_)))
                .collect::<Vec<_>>();
            exclusive_surfaces.sort_by_key(|l| std::cmp::Reverse(layer_rank(l.layer())));
            let non_exclusive_surfaces = self
                .layers
                .iter()
                .filter(|l| !matches!(l.effective_exclusive_zone(), ExclusiveZone::Exclusive(_)));
            for layer in exclusive_surfaces.into_iter().chain(non_exclusive_surfaces) {
                let surface = layer.wl_surface();

                with_surface_tree_downward(
                    surface,
                    (),
                    |_, _, _| TraversalAction::DoChildren(()),
                    |wl_surface, _, _| {
                        output.enter(wl_surface);
                    },
                    |_, _, _| true,
                );
                for (popup, _) in PopupManager::popups_for_surface(surface) {
                    let surface = popup.wl_surface();
                    with_surface_tree_downward(
                        surface,
                        (),
                        |_, _, _| TraversalAction::DoChildren(()),
                        |wl_surface, _, _| {
                            output.enter(wl_surface);
                        },
                        |_, _, _| true,
                    )
                }

                let data = layer.cached_state();

                let mut source = match data.exclusive_zone {
                    ExclusiveZone::Exclusive(_) | ExclusiveZone::Neutral => zone,
                    ExclusiveZone::DontCare => Rectangle::new(
                        Point::new(Saturating(output_rect.loc.x), Saturating(output_rect.loc.y)),
                        Size::new(Saturating(output_rect.size.w), Saturating(output_rect.size.h)),
                    ),
                };

                // adjust the copy rect to account for the margins
                if data.anchor.contains(Anchor::LEFT) {
                    source.size.w -= data.margin.left
                }
                if data.anchor.contains(Anchor::RIGHT) {
                    source.size.w -= data.margin.right
                }
                if data.anchor.contains(Anchor::TOP) {
                    source.size.h -= data.margin.top
                }
                if data.anchor.contains(Anchor::BOTTOM) {
                    source.size.h -= data.margin.bottom
                }

                let mut size: Size<_, Logical> = Size::new(Saturating(data.size.w), Saturating(data.size.h));
                size.w = size.w.min(source.size.w);
                size.h = size.h.min(source.size.h);
                if size.w.0 == 0 {
                    size.w.0 = if data.anchor.anchored_horizontally() {
                        source.size.w.0
                    } else {
                        source.size.w.0 / 2
                    };
                }
                if size.h.0 == 0 {
                    size.h.0 = if data.anchor.anchored_vertically() {
                        source.size.h.0
                    } else {
                        source.size.h.0 / 2
                    };
                }

                let x = if data.anchor.anchored_horizontally() {
                    source.loc.x + Saturating(data.margin.left) + Saturating((source.size.w.0 - size.w.0) / 2)
                } else if data.anchor.contains(Anchor::LEFT) {
                    source.loc.x + Saturating(data.margin.left)
                } else if data.anchor.contains(Anchor::RIGHT) {
                    source.loc.x + (source.size.w - size.w)
                } else {
                    source.loc.x + Saturating((source.size.w.0 / 2) - (size.w.0 / 2))
                };

                let y = if data.anchor.anchored_vertically() {
                    source.loc.y + Saturating(data.margin.top) + Saturating((source.size.h.0 - size.h.0) / 2)
                } else if data.anchor.contains(Anchor::TOP) {
                    source.loc.y + Saturating(data.margin.top)
                } else if data.anchor.contains(Anchor::BOTTOM) {
                    source.loc.y + (source.size.h - size.h)
                } else {
                    source.loc.y + Saturating((source.size.h.0 / 2) - (size.h.0 / 2))
                };

                let location: Point<i32, Logical> = (x.0, y.0).into();

                if let ExclusiveZone::Exclusive(amount) = data.exclusive_zone {
                    let amount = Saturating(exclusive_amount(amount));

                    match effective_exclusive_edge(&data) {
                        Some(Anchor::TOP) => {
                            let sum = amount + Saturating(data.margin.top);
                            zone.loc.y += sum;
                            zone.size.h -= sum;
                        }
                        Some(Anchor::BOTTOM) => {
                            zone.size.h -= amount + Saturating(data.margin.bottom);
                        }
                        Some(Anchor::LEFT) => {
                            let sum = amount + Saturating(data.margin.left);
                            zone.loc.x += sum;
                            zone.size.w -= sum;
                        }
                        Some(Anchor::RIGHT) => {
                            zone.size.w -= amount + Saturating(data.margin.right);
                        }
                        // The protocol handler lets through exactly one edge; anything else claims nothing.
                        Some(_) | None => {}
                    }
                }

                let size = Size::new(size.w.0.max(0), size.h.0.max(0));
                trace!("Setting layer to pos {:?} and size {:?}", location, size);
                let size_changed = layer.0.surface.with_pending_state(|state| {
                    state.size.replace(size).map(|old| old != size).unwrap_or(true)
                });
                changed = changed || size_changed;
                let initial_configure_sent = with_states(surface, |states| {
                    states
                        .data_map
                        .get::<LayerSurfaceData>()
                        .map(|data| data.lock().unwrap().initial_configure_sent)
                })
                .unwrap_or_default();

                // arrange should never automatically send an configure
                // event if the surface has not been configured already.
                // The spec mandates that the initial configure has to be
                // send in response of the initial commit of the surface.
                // That also guarantees that the client is able set a size
                // before committing the surface. By not respecting that
                // we would send a wrong size to the client and also violate
                // the spec by sending a configure event before a prior commit.
                if size_changed && initial_configure_sent {
                    layer.0.surface.send_pending_configure();
                }

                {
                    let mut layer_state = layer_state(layer);
                    if layer_state.location != Some(location) {
                        layer_state.location = Some(location);
                        changed = true;
                    }
                }
            }

            let zone = Rectangle::new(
                Point::new(zone.loc.x.0, zone.loc.y.0),
                Size::new(zone.size.w.0.max(0), zone.size.h.0.max(0)),
            );
            trace!("Remaining zone {:?}", zone);
            self.zone = zone;
        }

        changed
    }
}
