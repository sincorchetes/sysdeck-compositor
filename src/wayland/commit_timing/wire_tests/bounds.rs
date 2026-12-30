// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What a client can leave in the barrier heap of a surface

use super::*;
use crate::wayland::commit_timing::MAX_COMMIT_TIMER_BARRIERS;

const GET_SUBSURFACE: u16 = 1;
const FAR_FUTURE: u64 = 1 << 40;

impl Timing {
    fn held_barriers(&mut self) -> usize {
        let surface = self.client.server_surface(self.surface);
        with_states(&surface, |states| {
            states
                .data_map
                .get::<CommitTimerBarrierStateUserData>()
                .map_or(0, |state| state.lock().unwrap().barriers.len())
        })
    }

    /// The surface of the timer becomes a (synchronized) subsurface of a new surface
    fn make_sync_subsurface(&mut self) -> u32 {
        let parent = self.client.new_surface();
        let subcompositor = self.client.objects_of("wl_subcompositor")[0];
        self.client
            .make(subcompositor, GET_SUBSURFACE, &[], &[self.surface, parent]);
        parent
    }
}

#[test]
fn timed_commits_far_ahead_keep_a_bounded_heap_and_the_earliest_go_through() {
    let mut timing = Timing::new();
    let commits = MAX_COMMIT_TIMER_BARRIERS + 44;
    for i in 0..commits {
        timing.timestamp(FAR_FUTURE + i as u64, 0);
        timing.commit_scale(i as u32 + 1);
    }

    assert!(timing.client.protocol_error().is_none());
    assert_eq!(timing.held_barriers(), MAX_COMMIT_TIMER_BARRIERS);
    assert_eq!(timing.scale(), 44);
}

#[test]
fn the_timestamp_of_a_sync_subsurface_is_ignored() {
    let mut timing = Timing::new();
    let parent = timing.make_sync_subsurface();
    timing.timestamp(FAR_FUTURE, 0);
    timing.commit_scale(2);
    timing.client.send(parent, COMMIT, &[]);

    assert!(timing.client.protocol_error().is_none());
    assert_eq!(timing.held_barriers(), 0);
    assert!(timing.next_deadline().is_none());
    assert_eq!(timing.scale(), 2);
}
