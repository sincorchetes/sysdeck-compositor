// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::Mutex;

use wayland_server::DisplayHandle;

use super::{Cache, Cacheable, CachedState, MAX_CACHED_COMMITS};
use crate::utils::Serial;
use crate::wayland::test_support::TestServer;

/// A state that adds up what is merged into it, so the order and the count are visible
#[derive(Debug, Default)]
struct Total {
    added: u32,
    merges: u32,
}

impl Cacheable for Total {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        Total {
            added: std::mem::take(&mut self.added),
            merges: 0,
        }
    }

    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        into.added += self.added;
        into.merges += 1;
    }
}

fn commit_one(cache: &Mutex<CachedState<Total>>, id: u32, dh: &DisplayHandle) {
    cache.lock().unwrap().pending().added = 1;
    cache.commit(Some(Serial::from(id)), dh);
}

#[test]
fn commits_that_are_never_applied_do_not_pile_up_without_bound() {
    let server = TestServer::new();
    let dh = server.handle();
    let cache = Mutex::new(CachedState::<Total>::default());

    for id in 1..=500 {
        commit_one(&cache, id, &dh);
    }

    assert!(cache.lock().unwrap().cache.len() <= MAX_CACHED_COMMITS);
}

#[test]
fn merging_the_newest_commits_keeps_what_applying_them_one_by_one_gives() {
    let server = TestServer::new();
    let dh = server.handle();
    let cache = Mutex::new(CachedState::<Total>::default());

    for id in 1..=500 {
        commit_one(&cache, id, &dh);
    }
    cache.apply_state(Serial::from(500), &dh);

    assert_eq!(cache.lock().unwrap().current().added, 500);
}

#[test]
fn commits_below_the_limit_are_kept_apart() {
    let server = TestServer::new();
    let dh = server.handle();
    let cache = Mutex::new(CachedState::<Total>::default());

    for id in 1..=10 {
        commit_one(&cache, id, &dh);
    }

    assert_eq!(cache.lock().unwrap().cache.len(), 10);
}
