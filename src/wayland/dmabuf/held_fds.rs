// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A cap on the file descriptors a client leaves in `zwp_linux_buffer_params_v1` objects. Each
//! `add` gives the compositor a descriptor of its own, which stays until the params are used or
//! destroyed, so a client that makes params and never uses them could fill the descriptor table
//! of the compositor and leave every other client without one.

use std::collections::HashMap;

use wayland_server::backend::ClientId;

/// How many plane descriptors one client may keep in params that are not used yet. A client
/// describes a buffer (four planes at most) and creates it in the same flush, so it holds a
/// handful at a time; this is 64 four-plane buffers described at once, and still a small part of
/// the 16384 descriptors `sysdeck-wm` asks for.
pub(super) const MAX_HELD_PLANE_FDS: usize = 256;

/// How many plane descriptors each client keeps in its params
#[derive(Debug, Default)]
pub(super) struct HeldPlaneFds {
    per_client: HashMap<ClientId, usize>,
}

impl HeldPlaneFds {
    /// Counts one more descriptor for the client, unless it already keeps as many as it may
    pub(super) fn try_hold(&mut self, client: ClientId) -> bool {
        let held = self.per_client.entry(client).or_default();
        if *held >= MAX_HELD_PLANE_FDS {
            return false;
        }
        *held += 1;
        true
    }

    /// Forgets `count` descriptors the client no longer keeps in its params
    pub(super) fn release(&mut self, client: &ClientId, count: usize) {
        let Some(held) = self.per_client.get_mut(client) else {
            return;
        };
        *held = held.saturating_sub(count);
        if *held == 0 {
            self.per_client.remove(client);
        }
    }

    #[cfg(test)]
    pub(super) fn held_by(&self, client: &ClientId) -> usize {
        self.per_client.get(client).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::buffer::raw_client::RawClient;

    fn client_id() -> ClientId {
        RawClient::new().client.id()
    }

    #[test]
    fn a_client_may_hold_as_many_descriptors_as_the_cap_and_not_one_more() {
        let mut held = HeldPlaneFds::default();
        let client = client_id();
        for _ in 0..MAX_HELD_PLANE_FDS {
            assert!(held.try_hold(client.clone()));
        }
        assert!(!held.try_hold(client.clone()));
        assert_eq!(held.held_by(&client), MAX_HELD_PLANE_FDS);
    }

    #[test]
    fn released_descriptors_make_room_again() {
        let mut held = HeldPlaneFds::default();
        let client = client_id();
        for _ in 0..MAX_HELD_PLANE_FDS {
            held.try_hold(client.clone());
        }
        held.release(&client, 3);
        assert_eq!(held.held_by(&client), MAX_HELD_PLANE_FDS - 3);
        assert!(held.try_hold(client.clone()));
    }

    #[test]
    fn a_client_that_holds_nothing_is_forgotten() {
        let mut held = HeldPlaneFds::default();
        let client = client_id();
        held.try_hold(client.clone());
        held.try_hold(client.clone());
        held.release(&client, 5);
        assert!(held.per_client.is_empty());
    }

    #[test]
    fn the_cap_counts_each_client_apart() {
        let mut held = HeldPlaneFds::default();
        let raw = RawClient::new();
        let (greedy, other) = (raw.client.id(), raw.another_client().id());
        assert_ne!(greedy, other);
        for _ in 0..MAX_HELD_PLANE_FDS {
            held.try_hold(greedy.clone());
        }
        assert!(held.try_hold(other.clone()));
        assert_eq!(held.held_by(&other), 1);
    }
}
