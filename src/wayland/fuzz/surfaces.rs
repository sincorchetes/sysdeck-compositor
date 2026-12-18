// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the compositor of the fuzzer is told about the surfaces, and the client driven by hand to read it

use wayland_server::{Weak, protocol::wl_surface::WlSurface};

use super::client::FuzzClient;
use crate::wayland::compositor::{CompositorClientState, CompositorHandler};

/// The calls the compositor got about surfaces
#[derive(Default)]
pub(super) struct Surfaces {
    /// Weak: a surface the compositor holds on to is never dropped, and its states with it
    pub(super) created: Vec<Weak<WlSurface>>,
    /// (the subsurface, its parent)
    pub(super) subsurfaces: Vec<(Weak<WlSurface>, Weak<WlSurface>)>,
    pub(super) committed: usize,
    pub(super) destroyed: usize,
}

impl FuzzClient {
    /// How many surfaces the compositor was told about
    #[cfg(test)]
    pub(crate) fn surfaces_created(&self) -> usize {
        self.state.surfaces.created.len()
    }

    /// The (subsurface, parent) pairs the compositor was told about
    #[cfg(test)]
    pub(crate) fn subsurfaces_created(&self) -> Vec<(WlSurface, WlSurface)> {
        self.state
            .surfaces
            .subsurfaces
            .iter()
            .filter_map(|(surface, parent)| Some((surface.upgrade().ok()?, parent.upgrade().ok()?)))
            .collect()
    }

    /// How many commits became visible to the compositor
    #[cfg(test)]
    pub(crate) fn commits_seen(&self) -> usize {
        self.state.surfaces.committed
    }

    /// How many surfaces were destroyed
    #[cfg(test)]
    pub(crate) fn surfaces_destroyed(&self) -> usize {
        self.state.surfaces.destroyed
    }

    /// What the compositor keeps for the client
    #[cfg(test)]
    pub(crate) fn compositor_client_state(&self) -> &CompositorClientState {
        self.state.client_compositor_state(&self.client)
    }
}

impl FuzzClient {
    /// The compositor says that a blocker it added changed, as it does when a fence signals
    #[cfg(test)]
    pub(crate) fn blockers_cleared(&mut self) {
        let handle = self.display.handle();
        let client_state = self.state.client_compositor_state(&self.client);
        client_state.blocker_cleared(&mut self.state, &handle);
    }
}

/// Counters of the hooks a test put on a surface, and the ids to take them off
#[cfg(test)]
pub(crate) struct Hooks {
    pub(crate) pre_commit: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub(crate) post_commit: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub(crate) destruction: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    ids: (
        crate::wayland::compositor::HookId,
        crate::wayland::compositor::HookId,
        crate::wayland::compositor::HookId,
    ),
}

impl FuzzClient {
    /// Puts a hook of each kind on the surface that only counts how many times it ran
    #[cfg(test)]
    pub(crate) fn add_counting_hooks(&mut self, surface: &WlSurface) -> Hooks {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };

        use crate::wayland::compositor::{add_destruction_hook, add_post_commit_hook, add_pre_commit_hook};

        let counter = || Arc::new(AtomicUsize::new(0));
        let (pre, post, destruction) = (counter(), counter(), counter());
        let (p, q, r) = (pre.clone(), post.clone(), destruction.clone());
        let ids = (
            add_pre_commit_hook::<super::state::FuzzState, _>(surface, move |_, _, _| {
                p.fetch_add(1, Ordering::Relaxed);
            }),
            add_post_commit_hook::<super::state::FuzzState, _>(surface, move |_, _, _| {
                q.fetch_add(1, Ordering::Relaxed);
            }),
            add_destruction_hook::<super::state::FuzzState, _>(surface, move |_, _| {
                r.fetch_add(1, Ordering::Relaxed);
            }),
        );
        Hooks {
            pre_commit: pre,
            post_commit: post,
            destruction,
            ids,
        }
    }

    /// Takes the three hooks off the surface
    #[cfg(test)]
    pub(crate) fn remove_counting_hooks(&mut self, surface: &WlSurface, hooks: &Hooks) {
        use crate::wayland::compositor::{
            remove_destruction_hook, remove_post_commit_hook, remove_pre_commit_hook,
        };

        remove_pre_commit_hook(surface, &hooks.ids.0);
        remove_post_commit_hook(surface, &hooks.ids.1);
        remove_destruction_hook(surface, &hooks.ids.2);
    }
}
