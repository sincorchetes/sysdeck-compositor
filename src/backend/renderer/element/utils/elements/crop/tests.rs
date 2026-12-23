// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::super::test_probe::{Drawn, Probe, area, with_frame};
use super::*;
use crate::{
    backend::renderer::{Color32F, element::Kind, test::DummyRenderer, utils::CommitCounter},
    utils::Transform,
};

const SCALE: Scale<f64> = Scale { x: 1.0, y: 1.0 };

fn src(x: f64, y: f64, w: f64, h: f64) -> Rectangle<f64, Buffer> {
    Rectangle::new((x, y).into(), (w, h).into())
}

/// An element at (10,10) of 100x100 that shows (5,5) 200x200 of a buffer: two pixels of buffer for each
/// pixel of screen
fn element() -> Probe {
    Probe::new(area(10, 10, 100, 100), src(5.0, 5.0, 200.0, 200.0))
}

fn crop() -> CropRenderElement<Probe> {
    CropRenderElement::from_element(element(), SCALE, area(30, 40, 50, 50)).expect("they overlap")
}

#[test]
fn there_is_no_crop_where_the_crop_rect_and_the_element_do_not_overlap() {
    for rect in [area(500, 500, 10, 10), area(110, 10, 20, 20), area(30, 40, 0, 0)] {
        assert!(
            CropRenderElement::from_element(element(), SCALE, rect).is_none(),
            "{rect:?}"
        );
    }
}

#[test]
fn the_source_is_what_was_cropped_of_the_source_of_the_element() {
    let crop = crop();
    // (30,40) is (20,30) from the element, which is (40,60) of buffer from its (5,5): (45,65)
    assert_eq!(crop.src(), src(45.0, 65.0, 100.0, 100.0));
    assert_eq!(crop.geometry(SCALE), area(30, 40, 50, 50));
}

#[test]
fn a_crop_rect_that_goes_out_of_the_element_gives_only_the_part_that_overlaps() {
    let crop = CropRenderElement::from_element(element(), SCALE, area(0, 0, 40, 40)).unwrap();
    assert_eq!(crop.geometry(SCALE), area(10, 10, 30, 30));
    assert_eq!(crop.src(), src(5.0, 5.0, 60.0, 60.0));
}

#[test]
fn the_crop_rect_is_relative_to_the_element() {
    let mut crop = crop();
    assert_eq!(crop.element_crop_rect(SCALE), Some(area(20, 30, 50, 50)));

    crop.element.geometry = area(500, 500, 10, 10);
    assert_eq!(crop.element_crop_rect(SCALE), None);
    assert_eq!(crop.geometry(SCALE), Rectangle::default());
}

#[test]
fn an_element_that_only_touches_the_crop_rect_has_no_place() {
    let mut crop = crop();
    crop.element.geometry = area(80, 40, 10, 10);
    assert_eq!(crop.geometry(SCALE), Rectangle::default());
}

#[test]
fn the_damage_is_cut_to_the_crop_and_counted_from_its_corner() {
    let mut crop = crop();
    crop.element.damage = vec![area(0, 0, 100, 100), area(60, 60, 10, 10), area(0, 0, 5, 5)];

    let damage: Vec<_> = crop.damage_since(SCALE, None).into_iter().collect();
    // the crop rect is (20,30) 50x50 of the element
    assert_eq!(damage, vec![area(0, 0, 50, 50), area(40, 30, 10, 10)]);

    crop.element.geometry = area(500, 500, 10, 10);
    assert!(crop.damage_since(SCALE, None).into_iter().next().is_none());
}

#[test]
fn the_opaque_regions_are_cut_to_the_crop_and_counted_from_its_corner() {
    let mut crop = crop();
    crop.element.opaque = vec![area(0, 0, 100, 100), area(60, 60, 10, 10), area(0, 0, 5, 5)];

    let opaque: Vec<_> = crop.opaque_regions(SCALE).into_iter().collect();
    assert_eq!(opaque, vec![area(0, 0, 50, 50), area(40, 30, 10, 10)]);

    crop.element.geometry = area(500, 500, 10, 10);
    assert!(crop.opaque_regions(SCALE).into_iter().next().is_none());
}

#[test]
fn what_is_not_about_the_place_is_the_answer_of_the_element() {
    let mut crop = crop();
    crop.element.alpha = 0.3;
    crop.element.kind = Kind::Cursor;
    crop.element.transform = Transform::_90;
    crop.element.effect = true;
    assert_eq!(crop.alpha(), 0.3);
    assert_eq!(crop.kind(), Kind::Cursor);
    assert_eq!(crop.transform(), Transform::_90);
    assert!(crop.is_framebuffer_effect());
    assert_eq!(crop.id(), crop.element.id());
    assert_eq!(crop.current_commit(), CommitCounter::from(7usize));

    crop.element.effect = false;
    assert!(!crop.is_framebuffer_effect());
}

#[test]
fn drawing_and_capturing_go_to_the_element_as_they_are_given() {
    let crop = crop();
    let (damage, opaque) = ([area(1, 2, 3, 4)], [area(5, 6, 7, 8)]);
    with_frame(|renderer, frame| {
        RenderElement::<DummyRenderer>::draw(
            &crop,
            frame,
            src(1.0, 2.0, 3.0, 4.0),
            area(9, 9, 9, 9),
            &damage,
            &opaque,
            None,
        )
        .unwrap();
        RenderElement::<DummyRenderer>::capture_framebuffer(
            &crop,
            frame,
            src(4.0, 3.0, 2.0, 1.0),
            area(8, 8, 8, 8),
            &UserDataMap::new(),
        )
        .unwrap();
        let Some(UnderlyingStorage::SolidColor(color)) =
            RenderElement::<DummyRenderer>::underlying_storage(&crop, renderer)
        else {
            panic!("the element is a solid color");
        };
        assert_eq!(color, Color32F::new(0.1, 0.2, 0.3, 1.0));
    });

    assert_eq!(
        *crop.element.drawn.borrow(),
        vec![Drawn {
            src: src(1.0, 2.0, 3.0, 4.0),
            dst: area(9, 9, 9, 9),
            damage: damage.to_vec(),
            opaque: opaque.to_vec(),
        }]
    );
    assert_eq!(
        *crop.element.captured.borrow(),
        vec![(src(4.0, 3.0, 2.0, 1.0), area(8, 8, 8, 8))]
    );
}
