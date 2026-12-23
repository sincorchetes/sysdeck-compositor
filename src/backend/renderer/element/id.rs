// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The ids of render elements

use super::*;

#[derive(Debug, Clone)]
/// A unique id for a [`RenderElement`]
pub struct Id {
    inner: InnerId,
    namespace: Option<usize>,
}

#[derive(Debug, Clone)]
enum InnerId {
    #[cfg(feature = "wayland_frontend")]
    WaylandResource(ObjectId),
    External(Arc<ExternalId>),
}

#[derive(Debug, Clone)]
/// A weak reference to a unique id for a [`RenderElement`]
pub struct WeakId {
    inner: InnerWeakId,
    namespace: Option<usize>,
}

#[derive(Debug, Clone)]
enum InnerWeakId {
    #[cfg(feature = "wayland_frontend")]
    WaylandResource(ObjectId),
    External(Weak<ExternalId>),
}

#[derive(Debug, Clone)]
struct ExternalId(usize);

impl ExternalId {
    fn new() -> Self {
        ExternalId(external_id::next())
    }
}

impl Drop for ExternalId {
    fn drop(&mut self) {
        external_id::remove(self.0);
    }
}

impl PartialEq for Id {
    fn eq(&self, other: &Self) -> bool {
        self.namespace == other.namespace
            && match (&self.inner, &other.inner) {
                #[cfg(feature = "wayland_frontend")]
                (InnerId::WaylandResource(this_obj), InnerId::WaylandResource(other_obj)) => {
                    this_obj == other_obj
                }
                (InnerId::External(this_id), InnerId::External(other_id)) => Arc::ptr_eq(this_id, other_id),
                #[allow(unreachable_patterns)]
                _ => false,
            }
    }
}
impl Eq for Id {}

impl PartialEq for WeakId {
    fn eq(&self, other: &Self) -> bool {
        self.namespace == other.namespace
            && match (&self.inner, &other.inner) {
                #[cfg(feature = "wayland_frontend")]
                (InnerWeakId::WaylandResource(this_obj), InnerWeakId::WaylandResource(other_obj)) => {
                    this_obj == other_obj
                }
                (InnerWeakId::External(this_id), InnerWeakId::External(other_id)) => {
                    Weak::ptr_eq(this_id, other_id)
                }
                #[allow(unreachable_patterns)]
                _ => false,
            }
    }
}
impl Eq for WeakId {}

impl PartialEq<WeakId> for Id {
    fn eq(&self, other: &WeakId) -> bool {
        let this = self.downgrade();
        &this == other
    }
}

impl std::hash::Hash for Id {
    fn hash<H>(&self, state: &mut H)
    where
        H: std::hash::Hasher,
    {
        match &self.inner {
            #[cfg(feature = "wayland_frontend")]
            InnerId::WaylandResource(obj) => obj.hash(state),
            InnerId::External(arc) => {
                (Arc::as_ptr(arc) as usize).hash(state);
            }
        }
        self.namespace.hash(state);
    }
}

impl std::hash::Hash for WeakId {
    fn hash<H>(&self, state: &mut H)
    where
        H: std::hash::Hasher,
    {
        match &self.inner {
            #[cfg(feature = "wayland_frontend")]
            InnerWeakId::WaylandResource(obj) => obj.hash(state),
            InnerWeakId::External(arc) => {
                (Weak::as_ptr(arc) as usize).hash(state);
            }
        }
        self.namespace.hash(state);
    }
}

impl Id {
    /// Create an id from a [`Resource`]
    ///
    /// Note: Calling this function for the same [`Resource`]
    /// multiple times will return the same id.
    #[cfg(feature = "wayland_frontend")]
    pub fn from_wayland_resource<R: Resource>(resource: &R) -> Self {
        Id {
            inner: InnerId::WaylandResource(resource.id()),
            namespace: None,
        }
    }

    /// Create a new unique id
    ///
    /// Note: The id will be re-used once all instances of this [`Id`]
    /// are dropped.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Id {
            inner: InnerId::External(Arc::new(ExternalId::new())),
            namespace: None,
        }
    }

    /// Add a namespace to this id.
    ///
    /// This allows re-use of an `Id`, while still differentiating
    /// between multiple instances with a stable Hash.
    ///
    /// This is especially useful for elements implementing
    /// [`Element::is_framebuffer_effect`], where multiple instances
    /// of the same id in a single `DamageTracker`-call will
    /// degrade performance.
    pub fn namespaced(&self, namespace: usize) -> Self {
        Id {
            inner: self.inner.clone(),
            namespace: Some(namespace),
        }
    }

    /// Remove a previously applied namespace from the `Id`.
    pub fn unnamespaced(&self) -> Self {
        Id {
            inner: self.inner.clone(),
            namespace: None,
        }
    }

    /// Create a weak reference to this Id, which won't keep it from being re-used internally.
    pub fn downgrade(&self) -> WeakId {
        WeakId {
            inner: match &self.inner {
                #[cfg(feature = "wayland_frontend")]
                InnerId::WaylandResource(id) => InnerWeakId::WaylandResource(id.clone()),
                InnerId::External(arc) => InnerWeakId::External(Arc::downgrade(arc)),
            },
            namespace: self.namespace,
        }
    }
}

impl WeakId {
    /// Create `Id` from this weak handle, if it still exist
    pub fn upgrade(&self) -> Option<Id> {
        Some(Id {
            inner: match &self.inner {
                #[cfg(feature = "wayland_frontend")]
                InnerWeakId::WaylandResource(obj) => InnerId::WaylandResource(obj.clone()),
                InnerWeakId::External(weak) => InnerId::External(weak.upgrade()?),
            },
            namespace: self.namespace,
        })
    }
}

#[cfg(feature = "wayland_frontend")]
impl<R: Resource> From<&R> for Id {
    #[inline]
    fn from(resource: &R) -> Self {
        Id::from_wayland_resource(resource)
    }
}

#[cfg(test)]
mod tests;
