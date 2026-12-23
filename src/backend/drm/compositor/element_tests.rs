// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The elements the compositor makes of the elements it puts on a plane

use super::elements::{HolepunchRenderElement, OverlayPlaneElement};
use crate::{
    backend::renderer::{
        Frame, Renderer,
        element::{Element, Id, RenderElement},
        test::DummyRenderer,
        utils::{CommitCounter, OpaqueRegions},
    },
    utils::{Buffer, Physical, Rectangle, Scale, Transform, user_data::UserDataMap},
};

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

/// An element of a box with some part of it opaque
struct Part {
    id: Id,
    geometry: Rectangle<i32, Physical>,
    opaque: Vec<Rectangle<i32, Physical>>,
}

impl Element for Part {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        CommitCounter::default()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::default()
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geometry
    }

    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::from_slice(&self.opaque)
    }
}

impl<R: Renderer> RenderElement<R> for Part {
    fn draw(
        &self,
        _frame: &mut R::Frame<'_, '_>,
        _src: Rectangle<f64, Buffer>,
        _dst: Rectangle<i32, Physical>,
        _damage: &[Rectangle<i32, Physical>],
        _opaque_regions: &[Rectangle<i32, Physical>],
        _cache: Option<&UserDataMap>,
    ) -> Result<(), R::Error> {
        Ok(())
    }
}

fn part(geometry: Rectangle<i32, Physical>, opaque: &[Rectangle<i32, Physical>]) -> Part {
    Part {
        id: Id::new(),
        geometry,
        opaque: opaque.to_vec(),
    }
}

fn scale() -> Scale<f64> {
    Scale::from(1.0)
}

#[test]
fn a_hole_has_the_id_and_the_box_of_the_element_and_is_opaque_over_all_of_it() {
    let element = part(rect(100, 200, 50, 40), &[]);
    let id = Id::new();

    let hole = HolepunchRenderElement::from_render_element::<DummyRenderer, _>(id.clone(), &element, scale());

    assert_eq!(hole.id(), &id);
    assert_eq!(hole.geometry(scale()), rect(100, 200, 50, 40));
    assert_eq!(hole.transform(), Transform::Normal);
    assert_eq!(hole.src(), Rectangle::default());
    assert_eq!(hole.current_commit(), CommitCounter::default());
    assert_eq!(hole.opaque_regions(scale()).to_vec(), [rect(0, 0, 50, 40)]);
}

#[test]
fn a_hole_is_drawn_without_error() {
    let hole = HolepunchRenderElement::from_render_element::<DummyRenderer, _>(
        Id::new(),
        &part(rect(0, 0, 10, 10), &[]),
        scale(),
    );
    let mut renderer = DummyRenderer;
    let mut framebuffer = crate::backend::renderer::test::DummyFramebuffer;
    let mut frame = renderer
        .render(&mut framebuffer, (10, 10).into(), Transform::Normal)
        .expect("a frame");

    let drawn = RenderElement::<DummyRenderer>::draw(
        &hole,
        &mut frame,
        Rectangle::default(),
        rect(5, 5, 10, 10),
        &[rect(1, 1, 2, 2)],
        &[],
        None,
    );

    assert!(drawn.is_ok());
    let _ = frame.finish();
}

#[test]
fn an_overlay_is_the_box_of_the_opaque_part_where_the_element_is() {
    let element = part(
        rect(100, 200, 50, 40),
        &[rect(10, 10, 20, 20), rect(20, 15, 30, 10)],
    );

    let overlay = OverlayPlaneElement::from_render_element::<DummyRenderer, _>(Id::new(), &element, scale())
        .expect("it has opaque parts");

    assert_eq!(overlay.geometry(scale()), rect(110, 210, 40, 20));
    assert_eq!(
        overlay.opaque_regions(scale()).to_vec(),
        [rect(0, 0, 20, 20), rect(10, 5, 30, 10)]
    );
    assert_eq!(overlay.transform(), Transform::Normal);
    assert_eq!(overlay.src(), Rectangle::default());
    assert_eq!(overlay.current_commit(), CommitCounter::default());
    assert!(overlay.damage_since(scale(), None).is_empty());
}

#[test]
fn an_element_with_nothing_opaque_makes_no_overlay() {
    let clear = part(rect(0, 0, 50, 40), &[]);
    let empty = part(rect(0, 0, 50, 40), &[rect(5, 5, 0, 0)]);

    assert!(
        OverlayPlaneElement::from_render_element::<DummyRenderer, _>(Id::new(), &clear, scale()).is_none()
    );
    assert!(
        OverlayPlaneElement::from_render_element::<DummyRenderer, _>(Id::new(), &empty, scale()).is_none()
    );
}

#[test]
fn an_overlay_is_drawn_as_nothing() {
    let element = part(rect(0, 0, 10, 10), &[rect(0, 0, 10, 10)]);
    let overlay = OverlayPlaneElement::from_render_element::<DummyRenderer, _>(Id::new(), &element, scale())
        .expect("an overlay");
    let mut renderer = DummyRenderer;
    let mut framebuffer = crate::backend::renderer::test::DummyFramebuffer;
    let mut frame = renderer
        .render(&mut framebuffer, (10, 10).into(), Transform::Normal)
        .expect("a frame");

    let drawn = RenderElement::<DummyRenderer>::draw(
        &overlay,
        &mut frame,
        Rectangle::default(),
        rect(0, 0, 10, 10),
        &[],
        &[],
        None,
    );

    assert!(drawn.is_ok());
    let _ = frame.finish();
}
