// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The `Element`, `RenderElement` and `AsRenderElements` traits

use super::*;

/// The underlying storage for a element
#[derive(Debug, Clone)]
pub enum UnderlyingStorage<'a> {
    /// A wayland buffer
    #[cfg(feature = "wayland_frontend")]
    Wayland(&'a Buffer),
    /// A memory backed buffer
    Memory(&'a memory::MemoryBuffer),
    /// A solid color fill
    SolidColor(Color32F),
}

/// Defines the kind of an [`Element`]
///
/// This can give the backend a hint about how to handle the element
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum Kind {
    /// The element represents a cursor
    ///
    /// An element representing a cursor is expected to change infrequently.
    /// Not marking a cursor element as `Cursor` may result in lower performance and increased power usage.
    /// In contrast, marking elements that change frequently as `Cursor` can degrade performance significantly.
    Cursor,
    /// The element is a good candidate for scanout
    ///
    /// An element marked as a scanout candidate is expected to refresh frequently or with a constant rate.
    /// As such it makes a good candidate to save resources by placing it on an overlay plane, when using the drm backend
    /// (see [`DrmCompositor`](crate::backend::drm::compositor::DrmCompositor)).
    ///
    /// Examples of applications like this include video players or games. To detect good candidates compositor should
    /// employ heuristics. For example, it might keep track of the surface commit rate and mark surfaces hitting thresholds
    /// as scanout candidates.
    ///
    /// Note: You can select a different `Kind` every time you create the render element from e.g. a wayland surface.
    /// This means it is expected that compositors dynamically choose the appropriate `Kind` at runtime instead
    /// of relying on static configuration. E.g. it can make sense to switch back to `Unspecified` during very dynamic
    /// scenes like animations, as moving planes can be slow on certain hardware.
    ///
    /// Elements not marked as scanout candidates will never be considered, when selecting potential buffers for overlay planes.
    ScanoutCandidate,
    /// The element kind is unspecified
    #[default]
    Unspecified,
}

/// A single element
pub trait Element {
    /// Get the unique id of this element
    fn id(&self) -> &Id;
    /// Get the current commit position of this element
    fn current_commit(&self) -> CommitCounter;
    /// Get the location relative to the output
    fn location(&self, scale: Scale<f64>) -> Point<i32, Physical> {
        self.geometry(scale).loc
    }
    /// Get the src of the underlying buffer
    fn src(&self) -> Rectangle<f64, BufferCoords>;
    /// Get the transform of the underlying buffer
    fn transform(&self) -> Transform {
        Transform::Normal
    }
    /// Get the geometry relative to the output
    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical>;
    /// Get the damage since the provided commit relative to the element
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        if commit != Some(self.current_commit()) {
            DamageSet::from_slice(&[Rectangle::from_size(self.geometry(scale).size)])
        } else {
            DamageSet::default()
        }
    }
    /// Get the opaque regions of the element relative to the element
    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::default()
    }
    /// Returns an alpha value the element should be drawn with regardless of any
    /// already encoded alpha in it's underlying representation.
    fn alpha(&self) -> f32 {
        1.0
    }
    /// Returns the [`Kind`] for this element
    fn kind(&self) -> Kind {
        Kind::default()
    }
    /// Returns whether this elements is a "framebuffer effect".
    ///
    /// Returning `true` will cause implementations of `RenderElement::capture_framebuffer`
    /// to be called *before* the accompanying `RenderElement::draw` call, *if* the contents behind
    /// the element have changed.
    ///
    /// Additionally damage calculation will be altered to always include the whole area behind the
    /// element, if a capture is queued up, to make sure the framebuffer contents are available for capture.
    ///
    /// Any damage reported by this element will also cause `capture_framebuffer` to be called.
    fn is_framebuffer_effect(&self) -> bool {
        false
    }
}

/// A single render element
pub trait RenderElement<R: Renderer>: Element {
    /// Draw this element
    ///
    /// `cache` will only be `Some` if [`Element::is_framebuffer_effect`] returns `true`.
    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), R::Error>;

    /// Get the underlying storage of this element, may be used to optimize rendering (eg. drm planes)
    #[inline]
    fn underlying_storage(&self, renderer: &mut R) -> Option<UnderlyingStorage<'_>> {
        let _ = renderer;
        None
    }

    /// Notification, that the underlying framebuffer has changed allowing the element
    /// to blit the contents of the `frame`.
    ///
    /// Will only be called if `Element::is_framebuffer_effect` returns `true`.
    fn capture_framebuffer(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), R::Error> {
        let _ = (frame, src, dst, cache);
        tracing::error!(
            "is_framebuffer_effect without a capture_framebuffer implementation: nothing is captured"
        );
        Ok(())
    }
}

/// Types that can be converted into [`RenderElement`]s
pub trait AsRenderElements<R>
where
    R: Renderer,
{
    /// Type of the render element
    type RenderElement: RenderElement<R>;
    /// Returns render elements for a given position and scale
    fn render_elements<C: From<Self::RenderElement>>(
        &self,
        renderer: &mut R,
        location: Point<i32, Physical>,
        scale: Scale<f64>,
        alpha: f32,
    ) -> Vec<C>;
}
