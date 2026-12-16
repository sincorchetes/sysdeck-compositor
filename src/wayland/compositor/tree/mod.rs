// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use crate::{
    utils::{
        Serial,
        hook::{Hook, HookId},
    },
    wayland::compositor::SUBSURFACE_ROLE,
};

use super::{
    BufferAssignment, CompositorHandler, SurfaceAttributes, SurfaceData,
    cache::MultiCache,
    handlers::{SurfaceUserData, is_effectively_sync},
    transaction::{Blocker, PendingTransaction, TransactionQueue},
};
use std::{
    any::Any,
    fmt,
    sync::{Arc, Mutex, MutexGuard, atomic::Ordering},
};
use wayland_server::{
    DisplayHandle, Resource,
    protocol::{wl_output::Transform, wl_surface::WlSurface},
};

/// How many levels of subsurfaces a tree may have under its root surface
///
/// Several walks over the tree (commit, ancestry, the sync state) recurse once per level, and a client
/// can make a tree as deep as it has surfaces, so without a limit a long chain exhausts the stack.
pub(crate) const MAX_SUBSURFACE_DEPTH: usize = 64;

type CommitHook = dyn Fn(&mut dyn Any, &DisplayHandle, &WlSurface) + Send + Sync;
type DestructionHook = dyn Fn(&mut dyn Any, &WlSurface) + Send + Sync;

/// Node of a subsurface tree, holding some user specified data type U
/// at each node
///
/// This type is internal to Smithay, and should not appear in the
/// public API
///
/// It is a bidirectional tree, meaning we can move along it in both
/// direction (top-bottom or bottom-up). We are taking advantage of the
/// fact that lifetime of objects are decided by Wayland-server to ensure
/// the cleanup will be done properly, and we won't leak anything.
///
/// Each node also appears within its children list, to allow relative placement
/// between them.
pub(crate) struct PrivateSurfaceData {
    parent: Option<WlSurface>,
    children: Vec<WlSurface>,
    public_data: SurfaceData,
    pending_transaction: PendingTransaction,
    current_txid: Serial,
    pre_commit_hooks: Vec<Hook<CommitHook>>,
    post_commit_hooks: Vec<Hook<CommitHook>>,
    destruction_hooks: Vec<Hook<DestructionHook>>,
}

impl fmt::Debug for PrivateSurfaceData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrivateSurfaceData")
            .field("parent", &self.parent)
            .field("children", &self.children)
            .field("public_data", &self.public_data)
            .field("pending_transaction", &"...")
            .field("current_txid", &self.current_txid)
            .field("commit_hooks", &"...")
            .field("pre_commit_hooks.len", &self.pre_commit_hooks.len())
            .field("post_commit_hooks.len", &self.post_commit_hooks.len())
            .field("destruction_hooks.len", &self.destruction_hooks.len())
            .finish()
    }
}

/// An error type signifying that the surface already has a role and
/// cannot be assigned an other
///
/// Generated if you attempt a role operation on a surface that does
/// not have the role you asked for.
#[derive(Debug)]
pub struct AlreadyHasRole;

impl std::fmt::Display for AlreadyHasRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Surface already has a role.")
    }
}

impl std::error::Error for AlreadyHasRole {}

/// Why a surface could not be made the subsurface of another
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SetParentError {
    /// The surface has a role that is not the subsurface one, a parent already, or is the parent or
    /// an ancestor of the new parent
    AlreadyHasRole,
    /// The tree would have more than [`MAX_SUBSURFACE_DEPTH`] levels
    TooDeep,
}

pub enum Location {
    Before,
    After,
}

/// Possible actions to do after handling a node during tree traversal
#[derive(Debug)]
pub enum TraversalAction<T> {
    /// Traverse its children as well, providing them the data T
    DoChildren(T),
    /// Skip its children
    SkipChildren,
    /// Stop traversal completely
    Break,
}

mod commit;
mod hierarchy;
mod lifecycle;
mod roles_hooks;
mod state;
#[cfg(test)]
mod tests;
mod walk;

pub use state::*;
