// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The wl_region requests and the cap on the rectangles of a region

use super::*;

/*
 * wl_region
 */

/// How many rectangles a `wl_region` keeps; every commit clones the list and folds it, which is
/// quadratic, so a client must not make it as long as it likes. Later rectangles are ignored.
pub(super) const MAX_REGION_RECTS: usize = 1024;

pub(super) fn push_region_rect(
    region: &mut RegionAttributes,
    kind: RectangleKind,
    rect: Rectangle<i32, Logical>,
) {
    if region.rects.len() < MAX_REGION_RECTS {
        region.rects.push((kind, rect));
    }
}

/// User data of WlRegion
#[derive(Debug)]
pub struct RegionUserData {
    pub(crate) inner: Mutex<RegionAttributes>,
}

impl<D> Dispatch2<WlRegion, D> for RegionUserData
where
    D: CompositorHandler,
{
    fn request(
        &self,
        state: &mut D,
        client: &wayland_server::Client,
        _resource: &WlRegion,
        request: wl_region::Request,
        _dhandle: &DisplayHandle,
        _init: &mut wayland_server::DataInit<'_, D>,
    ) {
        let mut guard = self.inner.lock().unwrap();
        let client_scale = state.client_compositor_state(client).client_scale();

        match request {
            wl_region::Request::Add { x, y, width, height } => {
                if width > 0 && height > 0 {
                    let rect = Rectangle::<i32, Client>::new((x, y).into(), (width, height).into())
                        .to_f64()
                        .to_logical(client_scale)
                        .to_i32_round();
                    push_region_rect(&mut guard, RectangleKind::Add, rect);
                }
            }
            wl_region::Request::Subtract { x, y, width, height } => {
                if width > 0 && height > 0 {
                    let rect = Rectangle::<i32, Client>::new((x, y).into(), (width, height).into())
                        .to_f64()
                        .to_logical(client_scale)
                        .to_i32_round();
                    push_region_rect(&mut guard, RectangleKind::Subtract, rect);
                }
            }
            wl_region::Request::Destroy => {
                // all is handled by our destructor
            }
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod region_cap_tests {
    use super::{MAX_REGION_RECTS, push_region_rect};
    use crate::utils::Rectangle;
    use crate::wayland::compositor::{RectangleKind, RegionAttributes};

    fn rect(x: i32) -> Rectangle<i32, crate::utils::Logical> {
        Rectangle::new((x, 0).into(), (1, 1).into())
    }

    #[test]
    fn a_region_keeps_at_most_the_cap() {
        let mut region = RegionAttributes::default();
        for x in 0..(MAX_REGION_RECTS as i32 + 100) {
            push_region_rect(&mut region, RectangleKind::Add, rect(x));
        }
        assert_eq!(region.rects.len(), MAX_REGION_RECTS);
    }

    #[test]
    fn the_rectangles_before_the_cap_are_kept_in_order() {
        let mut region = RegionAttributes::default();
        push_region_rect(&mut region, RectangleKind::Add, rect(0));
        push_region_rect(&mut region, RectangleKind::Subtract, rect(1));
        assert!(matches!(region.rects[0].0, RectangleKind::Add));
        assert!(matches!(region.rects[1].0, RectangleKind::Subtract));
        assert_eq!(region.rects[1].1, rect(1));
    }
}
