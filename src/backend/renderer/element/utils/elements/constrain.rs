// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Constraining render elements to a reference rectangle

use super::*;

/// Defines the scale behavior for the constrain
#[derive(Debug, Copy, Clone)]
pub enum ConstrainScaleBehavior {
    /// Fit the element into the size, nothing will be cropped
    Fit,
    /// Zoom the element into the size, crops if the aspect ratio
    /// of the element does not match the aspect of the constrain
    /// size
    Zoom,
    /// Always stretch the element to the constrain size
    Stretch,
    /// Do not scale, but cut off at the constrain size
    CutOff,
}

bitflags::bitflags! {
    /// Defines how the elements should be aligned during constrain
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ConstrainAlign: u8 {
        /// Align to the top
        const TOP = 0b000001;
        /// Align to the left
        const LEFT = 0b000010;
        /// Align to the right
        const RIGHT = 0b000100;
        /// Align to the bottom
        const BOTTOM = 0b001000;
        /// Align to the top left
        ///
        /// Equals TOP | LEFT
        const TOP_LEFT = Self::TOP.bits() | Self::LEFT.bits();
        /// Align to the top right
        ///
        /// Equals TOP | RIGHT
        const TOP_RIGHT = Self::TOP.bits() | Self::RIGHT.bits();
        /// Align to the bottom left
        ///
        /// Equals BOTTOM | LEFt
        const BOTTOM_LEFT = Self::BOTTOM.bits() | Self::LEFT.bits();
        /// Align to the bottom left
        ///
        /// Equals BOTTOM | LEFT
        const BOTTOM_RIGHT = Self::BOTTOM.bits() | Self::RIGHT.bits();
        /// Align to the center
        ///
        /// Equals TOP | LEFT | BOTTOM | RIGHT
        const CENTER = Self::TOP.bits() | Self::LEFT.bits() | Self::BOTTOM.bits() | Self::RIGHT.bits();
    }
}

/// Convenience function to constrain something that implements [`AsRenderElements`]
///
/// See [`constrain_render_elements`] for more information
#[profiling::function]
#[allow(clippy::too_many_arguments)]
pub fn constrain_as_render_elements<R, E, C, L, S>(
    element: &E,
    renderer: &mut R,
    location: L,
    alpha: f32,
    constrain: Rectangle<i32, Physical>,
    reference: Rectangle<i32, Physical>,
    behavior: ConstrainScaleBehavior,
    align: ConstrainAlign,
    output_scale: S,
) -> impl Iterator<Item = C> + use<R, E, C, L, S>
where
    R: Renderer,
    E: AsRenderElements<R>,
    C: From<
        CropRenderElement<
            RelocateRenderElement<RescaleRenderElement<<E as AsRenderElements<R>>::RenderElement>>,
        >,
    >,
    L: Into<Point<i32, Physical>>,
    S: Into<Scale<f64>>,
{
    let location = location.into();
    let output_scale = output_scale.into();
    let elements: Vec<<E as AsRenderElements<R>>::RenderElement> =
        AsRenderElements::<R>::render_elements(element, renderer, location, output_scale, alpha);
    constrain_render_elements(
        elements,
        location,
        constrain,
        reference,
        behavior,
        align,
        output_scale,
    )
    .map(C::from)
}

/// Constrain render elements on a specific location with a specific size
///
/// * `origin` - Defines the origin for re-scaling
/// * `constrain` - Defines the rectangle on screen the elements should be constrain within
/// * `reference` - Defines the reference that should be used for constraining the elements,
///                 this is most commonly the bounding box or geometry of the elements
/// * `behavior` - Defines the behavior for scaling the elements reference in the constrain
/// * `align` - Defines how the scaled elements should be aligned within the constrain
/// * `scale` - The scale that was used to create the original elements
#[profiling::function]
pub fn constrain_render_elements<E>(
    elements: impl IntoIterator<Item = E>,
    origin: impl Into<Point<i32, Physical>>,
    constrain: Rectangle<i32, Physical>,
    reference: Rectangle<i32, Physical>,
    behavior: ConstrainScaleBehavior,
    align: ConstrainAlign,
    scale: impl Into<Scale<f64>>,
) -> impl Iterator<Item = CropRenderElement<RelocateRenderElement<RescaleRenderElement<E>>>>
where
    E: Element,
{
    let location = origin.into();
    let scale = scale.into();

    let element_scale = match behavior {
        ConstrainScaleBehavior::Fit => {
            let reference = reference.to_f64();
            let size = constrain.size.to_f64();
            let element_scale: Scale<f64> = size / reference.size;
            Scale::from(f64::min(element_scale.x, element_scale.y))
        }
        ConstrainScaleBehavior::Zoom => {
            let reference = reference.to_f64();
            let size = constrain.size.to_f64();
            let element_scale: Scale<f64> = size / reference.size;
            Scale::from(f64::max(element_scale.x, element_scale.y))
        }
        ConstrainScaleBehavior::Stretch => {
            let reference = reference.to_f64();
            let size = constrain.size.to_f64();
            size / reference.size
        }
        ConstrainScaleBehavior::CutOff => Scale::from(1.0),
    };

    let scaled_reference = reference.to_f64().upscale(element_scale);

    // Calculate the align offset
    let top_offset: f64 = if align.contains(ConstrainAlign::TOP | ConstrainAlign::BOTTOM) {
        (constrain.size.h as f64 - scaled_reference.size.h) / 2f64
    } else if align.contains(ConstrainAlign::BOTTOM) {
        constrain.size.h as f64 - scaled_reference.size.h
    } else {
        0f64
    };

    let left_offset: f64 = if align.contains(ConstrainAlign::LEFT | ConstrainAlign::RIGHT) {
        (constrain.size.w as f64 - scaled_reference.size.w) / 2f64
    } else if align.contains(ConstrainAlign::RIGHT) {
        constrain.size.w as f64 - scaled_reference.size.w
    } else {
        0f64
    };

    let align_offset: Point<f64, Physical> = Point::from((left_offset, top_offset));

    // We need to offset the elements by the reference loc or otherwise
    // the element could be positioned outside of our constrain rect.
    let reference_offset =
        reference.loc.to_f64() - Point::from((scaled_reference.loc.x, scaled_reference.loc.y));

    // Final offset
    let offset = (reference_offset + align_offset).to_i32_round();

    // A reference without size gives an infinite or undefined scale: nothing is drawn then.
    let scalable = reference_has_size(reference, behavior);

    elements
        .into_iter()
        .filter(move |_| scalable)
        .map(move |e| RescaleRenderElement::from_element(e, location, element_scale))
        .map(move |e| RelocateRenderElement::from_element(e, offset, Relocate::Relative))
        .filter_map(move |e| CropRenderElement::from_element(e, scale, constrain))
}

/// Whether `reference` can be the divisor of a scale: `CutOff` never divides by it
pub(super) fn reference_has_size(
    reference: Rectangle<i32, Physical>,
    behavior: ConstrainScaleBehavior,
) -> bool {
    matches!(behavior, ConstrainScaleBehavior::CutOff) || (reference.size.w > 0 && reference.size.h > 0)
}

#[cfg(test)]
mod reference_tests {
    use super::{ConstrainScaleBehavior, Rectangle, reference_has_size};

    #[test]
    pub(super) fn a_reference_without_size_cannot_scale() {
        let empty = Rectangle::new((0, 0).into(), (0, 10).into());
        for behavior in [
            ConstrainScaleBehavior::Fit,
            ConstrainScaleBehavior::Zoom,
            ConstrainScaleBehavior::Stretch,
        ] {
            assert!(!reference_has_size(empty, behavior));
        }
        assert!(reference_has_size(empty, ConstrainScaleBehavior::CutOff));
    }

    #[test]
    pub(super) fn a_reference_with_size_can_scale() {
        let sized = Rectangle::new((0, 0).into(), (4, 3).into());
        assert!(reference_has_size(sized, ConstrainScaleBehavior::Fit));
    }
}
