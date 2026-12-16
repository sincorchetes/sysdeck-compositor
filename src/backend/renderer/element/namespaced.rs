// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! An element that namespaces the id of another one

use super::*;

/// [`Element`] wrapper namespacing the [`Id`] of the internal element.
///
/// See [`Id::namespaced`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NamespacedElement<E: Element> {
    inner: E,
    namespace: Id,
}

impl<E: Element> NamespacedElement<E> {
    /// Create a new `NamespacedElement` wrapping `elem` and using
    /// `namespace` to namespace the elements id.
    pub fn new(elem: E, namespace: usize) -> Self {
        let namespace = elem.id().namespaced(namespace);
        NamespacedElement {
            inner: elem,
            namespace,
        }
    }

    /// Extract the inner element
    pub fn into_inner(self) -> E {
        self.inner
    }
}

impl<E: Element> AsRef<E> for NamespacedElement<E> {
    fn as_ref(&self) -> &E {
        &self.inner
    }
}

impl<E: Element> AsMut<E> for NamespacedElement<E> {
    fn as_mut(&mut self) -> &mut E {
        &mut self.inner
    }
}

impl<E: Element> Element for NamespacedElement<E> {
    fn id(&self) -> &Id {
        &self.namespace
    }

    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }

    fn src(&self) -> Rectangle<f64, BufferCoords> {
        self.inner.src()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }

    fn location(&self, scale: Scale<f64>) -> Point<i32, Physical> {
        self.inner.location(scale)
    }

    fn transform(&self) -> Transform {
        self.inner.transform()
    }

    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        self.inner.opaque_regions(scale)
    }

    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }

    fn kind(&self) -> Kind {
        self.inner.kind()
    }

    fn is_framebuffer_effect(&self) -> bool {
        self.inner.is_framebuffer_effect()
    }
}

impl<R: Renderer, E: Element + RenderElement<R>> RenderElement<R> for NamespacedElement<E> {
    fn draw(
        &self,
        frame: &mut <R>::Frame<'_, '_>,
        src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), <R>::Error> {
        self.inner.draw(frame, src, dst, damage, opaque_regions, cache)
    }

    fn underlying_storage(&self, renderer: &mut R) -> Option<UnderlyingStorage<'_>> {
        self.inner.underlying_storage(renderer)
    }

    fn capture_framebuffer(
        &self,
        frame: &mut <R>::Frame<'_, '_>,
        src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), <R>::Error> {
        self.inner.capture_framebuffer(frame, src, dst, cache)
    }
}
