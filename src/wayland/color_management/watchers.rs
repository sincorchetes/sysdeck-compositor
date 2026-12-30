// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The objects that wait to be told a description changed
//!
//! A client creates them at will, so the dead ones are dropped in batches: pruning on
//! every new watcher would make creating `n` of them cost `n²` liveness checks.

use wayland_server::{Resource, Weak};

/// The list is never pruned below this length, so small lists are not pruned at all
const FIRST_PRUNE: usize = 16;

/// Whether a watcher still has an object to tell
pub(crate) trait Alive {
    fn is_alive(&self) -> bool;
}

impl<I: Resource> Alive for Weak<I> {
    fn is_alive(&self) -> bool {
        Weak::is_alive(self)
    }
}

/// Watchers, dead ones included until the next prune
///
/// A prune happens when the list has doubled since the last one, so each new watcher
/// costs a constant number of checks on average, and the list holds at most twice the
/// watchers alive at the last prune, or [`FIRST_PRUNE`].
#[derive(Debug)]
pub(crate) struct Watchers<W> {
    list: Vec<W>,
    prune_at: usize,
}

impl<W> Default for Watchers<W> {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            prune_at: FIRST_PRUNE,
        }
    }
}

impl<W: Alive> Watchers<W> {
    /// Adds a watcher, dropping the dead ones first if the list has doubled
    pub(crate) fn push(&mut self, watcher: W) {
        if self.list.len() >= self.prune_at {
            self.prune();
        }
        self.list.push(watcher);
    }

    /// Drops the dead watchers
    pub(crate) fn prune(&mut self) {
        self.list.retain(Alive::is_alive);
        self.prune_at = (self.list.len() * 2).max(FIRST_PRUNE);
    }

    /// Every watcher kept, the dead ones since the last prune included
    pub(crate) fn iter(&self) -> impl Iterator<Item = &W> {
        self.list.iter()
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.list.len()
    }
}

#[cfg(test)]
mod tests;
