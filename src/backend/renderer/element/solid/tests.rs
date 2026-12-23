// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use crate::backend::renderer::{element::UnderlyingStorage, test::DummyRenderer};

const COLOR: Color32F = Color32F::new(0.1, 0.2, 0.3, 1.0);
const OTHER: Color32F = Color32F::new(0.4, 0.5, 0.6, 1.0);

fn element(buffer: &SolidColorBuffer) -> SolidColorRenderElement {
    SolidColorRenderElement::from_buffer(buffer, (0, 0), 1.0, 1.0, Kind::Unspecified)
}

fn commit(buffer: &SolidColorBuffer) -> CommitCounter {
    element(buffer).current_commit()
}

#[test]
fn a_buffer_keeps_the_color_it_was_given() {
    assert_eq!(SolidColorBuffer::new((4, 4), COLOR).color(), COLOR);
    assert_eq!(SolidColorBuffer::default().color(), Color32F::default());
}

#[test]
fn resizing_counts_a_commit_only_when_the_size_changes() {
    let mut buffer = SolidColorBuffer::new((4, 4), COLOR);
    let before = commit(&buffer);

    buffer.resize((4, 4));
    assert_eq!(commit(&buffer), before, "the same size");

    buffer.resize((5, 4));
    assert_ne!(commit(&buffer), before, "another size");
    assert_eq!(element(&buffer).geometry(Scale::from(1.0)).size, (5, 4).into());
}

#[test]
fn setting_the_color_counts_a_commit_only_when_the_color_changes() {
    let mut buffer = SolidColorBuffer::new((4, 4), COLOR);
    let before = commit(&buffer);

    buffer.set_color(COLOR);
    assert_eq!(commit(&buffer), before, "the same color");

    buffer.set_color(OTHER);
    assert_ne!(commit(&buffer), before, "another color");
    assert_eq!(buffer.color(), OTHER);
}

#[test]
fn update_counts_a_commit_when_the_size_or_the_color_changes_and_not_when_neither_does() {
    let start = SolidColorBuffer::new((4, 4), COLOR);
    let before = commit(&start);

    let mut same = start.clone();
    same.update((4, 4), COLOR);
    assert_eq!(commit(&same), before, "neither");

    let mut size = start.clone();
    size.update((6, 4), COLOR);
    assert_ne!(commit(&size), before, "only the size");
    assert_eq!(size.color(), COLOR);

    let mut color = start.clone();
    color.update((4, 4), OTHER);
    assert_ne!(commit(&color), before, "only the color");
    assert_eq!(element(&color).geometry(Scale::from(1.0)).size, (4, 4).into());
    assert_eq!(color.color(), OTHER);

    let mut both = start;
    both.update((6, 6), OTHER);
    assert_ne!(commit(&both), before, "both");
    assert_eq!(both.color(), OTHER);
}

#[test]
fn an_element_from_a_buffer_has_its_place_its_source_its_color_and_its_kind() {
    let buffer = SolidColorBuffer::new((10, 6), COLOR);
    let element = SolidColorRenderElement::from_buffer(&buffer, (3, 4), 2.0, 0.5, Kind::Cursor);

    let scale = Scale::from(2.0);
    assert_eq!(
        element.geometry(scale),
        Rectangle::<i32, Physical>::new((3, 4).into(), (20, 12).into())
    );
    assert_eq!(
        element.src(),
        Rectangle::<f64, Buffer>::new((0.0, 0.0).into(), (20.0, 12.0).into())
    );
    assert_eq!(element.color(), COLOR * 0.5);
    assert_eq!(element.alpha(), 0.5);
    assert_eq!(element.kind(), Kind::Cursor);
    assert_eq!(element.current_commit(), commit(&buffer));
}

#[test]
fn only_an_opaque_color_is_opaque_over_the_whole_element() {
    let size = (8, 8).into();
    let opaque = SolidColorRenderElement::new(
        Id::new(),
        Rectangle::new((1, 1).into(), size),
        0usize,
        COLOR,
        Kind::Unspecified,
    );
    let clear = SolidColorRenderElement::new(
        Id::new(),
        Rectangle::new((1, 1).into(), size),
        0usize,
        Color32F::new(0.1, 0.2, 0.3, 0.5),
        Kind::Unspecified,
    );
    let scale = Scale::from(1.0);
    assert_eq!(&*opaque.opaque_regions(scale), &[Rectangle::from_size(size)]);
    assert!(clear.opaque_regions(scale).is_empty());
}

#[test]
fn an_element_says_the_color_it_is_underneath() {
    let mut renderer = DummyRenderer;
    let element = element(&SolidColorBuffer::new((2, 2), COLOR));
    let Some(UnderlyingStorage::SolidColor(color)) =
        RenderElement::<DummyRenderer>::underlying_storage(&element, &mut renderer)
    else {
        panic!("a solid color element is a solid color");
    };
    assert_eq!(color, COLOR);
}

#[test]
fn a_buffer_gives_one_element_at_the_place_with_the_alpha() {
    let mut renderer = DummyRenderer;
    let buffer = SolidColorBuffer::new((5, 3), COLOR);
    let elements = AsRenderElements::<DummyRenderer>::render_elements::<SolidColorRenderElement>(
        &buffer,
        &mut renderer,
        (7, 9).into(),
        Scale::from(2.0),
        0.5,
    );
    assert_eq!(elements.len(), 1);
    assert_eq!(
        elements[0].geometry(Scale::from(2.0)),
        Rectangle::<i32, Physical>::new((7, 9).into(), (10, 6).into())
    );
    assert_eq!(elements[0].color(), COLOR * 0.5);
    assert_eq!(elements[0].id(), element(&buffer).id());
}
