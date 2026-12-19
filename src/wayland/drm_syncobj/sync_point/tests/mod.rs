// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the timelines and the points of explicit sync, on a real render node

use super::*;
use crate::wayland::drm_syncobj::test_device::{ClientTimeline, gpu};

mod events;
mod point;
mod timeline;

/// A timeline the compositor imported from a client that made it on its own device
fn imported(device: &DrmDeviceFd) -> (DrmTimeline, ClientTimeline) {
    let client = ClientTimeline::new();
    let timeline = DrmTimeline::new(device, client.fd()).unwrap();
    (timeline, client)
}

fn point_of(timeline: &DrmTimeline, point: u64) -> DrmSyncPoint {
    DrmSyncPoint {
        timeline: timeline.clone(),
        point,
    }
}
