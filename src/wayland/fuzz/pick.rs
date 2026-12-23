// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Which object the client talks to next, and which of its requests it sends

use wayland_server::backend::protocol::Interface;

use super::rng::Rng;

/// An object the client has
pub(super) struct Object {
    pub(super) id: u32,
    pub(super) interface: &'static Interface,
    pub(super) version: u32,
}

/// The object to talk to: half of the time one that can make other objects, so that the run does not
/// spend itself on the leaves of a long list of managers
pub(super) fn choose<'a>(rng: &mut Rng, objects: &'a [Object]) -> &'a Object {
    let makers: Vec<_> = objects
        .iter()
        .filter(|object| {
            object
                .interface
                .requests
                .iter()
                .any(|request| request.since <= object.version && request.child_interface.is_some())
        })
        .collect();
    if makers.is_empty() || rng.chance(2) {
        rng.pick(objects)
    } else {
        // `pick` gives a `&&Object` here, and the deref is what makes it the `&Object` that is returned. Clippy
        // says the deref is automatic, and without it this does not compile.
        #[allow(clippy::explicit_auto_deref)]
        {
            *rng.pick(&makers)
        }
    }
}

/// The request to send: mostly one the object's version has, often one that makes a new object (the
/// requests that reach deep need objects to work on), now and then any at all
pub(super) fn opcode(rng: &mut Rng, object: &Object) -> usize {
    let requests = object.interface.requests;
    let known: Vec<usize> = (0..requests.len())
        .filter(|at| requests[*at].since <= object.version)
        .collect();
    let making: Vec<usize> = known
        .iter()
        .copied()
        .filter(|at| requests[*at].child_interface.is_some())
        .collect();
    if rng.chance(10) || known.is_empty() {
        rng.below(requests.len())
    } else if !making.is_empty() && rng.chance(2) {
        *rng.pick(&making)
    } else {
        *rng.pick(&known)
    }
}
