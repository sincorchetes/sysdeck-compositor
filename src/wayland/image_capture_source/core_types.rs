// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The image capture source and its handles

use super::*;

// ============================================================================
// Core types
// ============================================================================

/// Counter for generating unique source IDs.
pub(super) static NEXT_SOURCE_ID: AtomicUsize = AtomicUsize::new(1);

/// Inner state for an image capture source.
#[derive(Debug)]
pub(super) struct ImageCaptureSourceInner {
    pub(super) id: usize,
    pub(super) alive: AtomicBool,
    pub(super) instances: Mutex<Vec<Weak<ExtImageCaptureSourceV1>>>,
}

/// Weak reference to an [`ImageCaptureSource`].
#[derive(Debug, Clone)]
pub struct ImageCaptureSourceWeakHandle {
    pub(super) inner: std::sync::Weak<(ImageCaptureSourceInner, UserDataMap)>,
}

impl ImageCaptureSourceWeakHandle {
    /// Attempt to upgrade to a strong [`ImageCaptureSource`] reference.
    pub fn upgrade(&self) -> Option<ImageCaptureSource> {
        Some(ImageCaptureSource {
            inner: self.inner.upgrade()?,
        })
    }
}

/// An opaque handle to an image capture source.
///
/// This represents a capturable resource. The actual type of resource
/// (output, toplevel, or custom) is determined by what the compositor stores
/// in [`Self::user_data()`].
#[derive(Debug, Clone)]
pub struct ImageCaptureSource {
    pub(super) inner: Arc<(ImageCaptureSourceInner, UserDataMap)>,
}

impl PartialEq for ImageCaptureSource {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for ImageCaptureSource {}

impl std::hash::Hash for ImageCaptureSource {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id().hash(state);
    }
}

impl ImageCaptureSource {
    /// Create a new image capture source.
    ///
    /// Used internally when sources are created from outputs or toplevels.
    /// Compositors implementing custom source types can also use this directly.
    pub fn new() -> Self {
        Self {
            inner: Arc::new((
                ImageCaptureSourceInner {
                    id: NEXT_SOURCE_ID.fetch_add(1, Ordering::Relaxed),
                    alive: AtomicBool::new(true),
                    instances: Mutex::new(Vec::new()),
                },
                UserDataMap::new(),
            )),
        }
    }

    /// Get the unique identifier for this capture source.
    pub fn id(&self) -> usize {
        self.inner.0.id
    }

    /// Check if this capture source is still valid.
    pub fn alive(&self) -> bool {
        self.inner.0.alive.load(Ordering::Acquire)
    }

    /// Access the [`UserDataMap`] for storing compositor-specific data.
    pub fn user_data(&self) -> &UserDataMap {
        &self.inner.1
    }

    /// Create a weak reference to this source.
    pub fn downgrade(&self) -> ImageCaptureSourceWeakHandle {
        ImageCaptureSourceWeakHandle {
            inner: Arc::downgrade(&self.inner),
        }
    }

    /// Retrieve an [`ImageCaptureSource`] from an existing protocol resource.
    pub fn from_resource(resource: &ExtImageCaptureSourceV1) -> Option<Self> {
        resource
            .data::<ImageCaptureSourceData>()
            .map(|d| d.source.clone())
    }

    /// Add a protocol resource instance to this source.
    pub fn add_instance(&self, resource: &ExtImageCaptureSourceV1) {
        self.inner.0.instances.lock().unwrap().push(resource.downgrade());
    }

    /// Mark this source as destroyed.
    pub(super) fn mark_destroyed(&self) {
        self.inner.0.alive.store(false, Ordering::Release);
    }
}

impl Default for ImageCaptureSource {
    fn default() -> Self {
        Self::new()
    }
}

/// User data associated with an [`ExtImageCaptureSourceV1`] resource.
#[derive(Debug)]
pub struct ImageCaptureSourceData {
    /// The capture source this resource represents.
    pub source: ImageCaptureSource,
}
