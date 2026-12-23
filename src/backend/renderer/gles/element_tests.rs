// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The elements that draw with a shader of the renderer, on the software device of EGL

use super::element::{PixelShaderElement, TextureShaderElement};
use super::*;
use crate::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Color32F, ExportMem, Frame, Offscreen, Renderer,
            element::{Element, Id, Kind, RenderElement, texture::TextureRenderElement},
            gles::context_activation_tests::test_renderer,
        },
    },
    utils::{Buffer as BufferCoord, Logical, Physical, Rectangle, Scale, Size, Transform},
};

const PIXEL_SHADER: &str = "
precision highp float;
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
void main() {
    gl_FragColor = vec4(1.0, 0.0, 0.0, 1.0) * alpha;
}
";

/// A texture shader that gives the blue and the red channels to each other
const SWAP_SHADER: &str = "
//_DEFINES_
precision highp float;
uniform sampler2D tex;
uniform float alpha;
varying vec2 v_coords;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
void main() {
    vec4 color = texture2D(tex, v_coords);
    gl_FragColor = vec4(color.b, color.g, color.r, color.a) * alpha;
}
";

pub(super) fn logical(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

pub(super) fn pixel_element(
    renderer: &mut GlesRenderer,
    area: Rectangle<i32, Logical>,
    alpha: f32,
) -> PixelShaderElement {
    let program = renderer
        .compile_custom_pixel_shader(PIXEL_SHADER, &[])
        .expect("a shader");
    PixelShaderElement::new(program, area, None, alpha, Vec::new(), Kind::Cursor)
}

/// The pixels `RGBA` of a canvas of `size` that `draw` painted on, over nothing
pub(super) fn painted(
    renderer: &mut GlesRenderer,
    size: i32,
    draw: impl FnOnce(&mut GlesFrame<'_, '_>),
) -> Vec<[u8; 4]> {
    let extent = Size::<i32, BufferCoord>::from((size, size));
    let mut target = Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, extent).unwrap();
    {
        let mut framebuffer = renderer.bind(&mut target).unwrap();
        let mut frame = renderer
            .render(&mut framebuffer, (size, size).into(), Transform::Normal)
            .unwrap();
        frame
            .clear(
                Color32F::TRANSPARENT,
                &[Rectangle::from_size((size, size).into())],
            )
            .unwrap();
        draw(&mut frame);
        let sync = frame.finish().unwrap();
        renderer.wait(&sync).unwrap();
    }
    let mapping = renderer
        .copy_texture(&target, Rectangle::from_size(extent), Fourcc::Abgr8888)
        .unwrap();
    renderer
        .map_texture(&mapping)
        .unwrap()
        .as_chunks::<4>()
        .0
        .to_vec()
}

#[test]
fn a_pixel_shader_element_says_where_it_is_how_it_looks_and_what_it_is() {
    let mut renderer = test_renderer();
    let mut element = pixel_element(&mut renderer, logical(10, 20, 30, 40), 0.5);
    let other = pixel_element(&mut renderer, logical(0, 0, 1, 1), 1.0);

    assert_ne!(element.id(), other.id());
    assert_eq!(
        element.geometry(Scale::from(2.0)),
        Rectangle::<i32, Physical>::new((20, 40).into(), (60, 80).into())
    );
    assert_eq!(
        element.src(),
        Rectangle::<f64, BufferCoord>::from_size((30.0, 40.0).into())
    );
    assert_eq!(element.alpha(), 0.5);
    assert_eq!(element.kind(), Kind::Cursor);
    assert!(element.opaque_regions(Scale::from(1.0)).is_empty());
    assert!(element.underlying_storage(&mut renderer).is_none());
    element.resize(logical(10, 20, 30, 40), Some(vec![logical(0, 0, 5, 5)]));
    assert_eq!(
        element.opaque_regions(Scale::from(2.0)).to_vec(),
        [Rectangle::<i32, Physical>::new((0, 0).into(), (10, 10).into())]
    );
}

#[test]
fn a_pixel_shader_element_counts_a_commit_when_what_it_draws_changes_and_not_when_it_does_not() {
    let mut renderer = test_renderer();
    let mut element = pixel_element(&mut renderer, logical(0, 0, 4, 4), 1.0);
    let start = element.current_commit();

    element.resize(logical(0, 0, 4, 4), None);
    assert_eq!(element.current_commit(), start, "the same area, the same regions");
    element.resize(logical(0, 0, 5, 4), None);
    let moved = element.current_commit();
    assert_ne!(moved, start);
    element.resize(logical(0, 0, 5, 4), Some(vec![logical(0, 0, 1, 1)]));
    let opaque = element.current_commit();
    assert_ne!(opaque, moved, "the same area, other regions");
    element.update_uniforms(Vec::new());
    assert_ne!(element.current_commit(), opaque);
}

#[test]
fn a_pixel_shader_element_draws_its_shader_where_its_place_and_its_damage_are() {
    let mut renderer = test_renderer();
    let element = pixel_element(&mut renderer, logical(1, 1, 2, 2), 1.0);
    let place = Rectangle::<i32, Physical>::new((1, 1).into(), (2, 2).into());

    let pixels = painted(&mut renderer, 4, |frame| {
        RenderElement::<GlesRenderer>::draw(
            &element,
            frame,
            element.src(),
            place,
            &[Rectangle::from_size((2, 2).into())],
            &[],
            None,
        )
        .unwrap();
    });

    for y in 0..4 {
        for x in 0..4 {
            let inside = (1..3).contains(&x) && (1..3).contains(&y);
            let expected = if inside { [255, 0, 0, 255] } else { [0, 0, 0, 0] };
            assert_eq!(pixels[(y * 4 + x) as usize], expected, "{x},{y}");
        }
    }
}

pub(super) fn texture_element(
    renderer: &mut GlesRenderer,
    alpha: f32,
    transform: Transform,
    kind: Kind,
) -> TextureShaderElement {
    let program = renderer
        .compile_custom_texture_shader(SWAP_SHADER, &[])
        .expect("a shader");
    let bytes: Vec<u8> = [[255u8, 0, 0, 255]; 4].concat();
    let texture = renderer
        .import_memory(&bytes, Fourcc::Abgr8888, Size::from((2, 2)), false)
        .unwrap();
    let inner = TextureRenderElement::from_static_texture(
        Id::new(),
        renderer.context_id(),
        (1.0, 1.0),
        texture,
        1,
        transform,
        Some(alpha),
        None,
        None,
        Some(vec![Rectangle::from_size((2, 2).into())]),
        kind,
    );
    TextureShaderElement::new(inner, program, Vec::new())
}

#[test]
fn a_texture_shader_element_is_what_its_texture_element_is_with_an_id_of_its_own() {
    let mut renderer = test_renderer();
    let element = texture_element(&mut renderer, 0.75, Transform::Normal, Kind::Unspecified);
    let other = texture_element(&mut renderer, 1.0, Transform::Normal, Kind::Unspecified);
    let scale = Scale::from(1.0);

    assert_ne!(element.id(), other.id());
    assert_eq!(element.alpha(), 0.75);
    assert_eq!(
        element.geometry(scale),
        Rectangle::<i32, Physical>::new((1, 1).into(), (2, 2).into())
    );
    assert_eq!(element.location(scale), (1, 1).into());
    assert_eq!(element.transform(), Transform::Normal);
    assert_eq!(element.kind(), Kind::Unspecified);
    assert_eq!(
        element.src(),
        Rectangle::<f64, BufferCoord>::from_size((2.0, 2.0).into())
    );
    assert!(
        element.opaque_regions(scale).is_empty(),
        "what is seen through is not opaque"
    );
    assert_eq!(
        other.opaque_regions(scale).to_vec(),
        [Rectangle::<i32, Physical>::from_size((2, 2).into())]
    );
    assert_eq!(
        element.damage_since(scale, None).to_vec(),
        [Rectangle::<i32, Physical>::from_size((2, 2).into())],
        "with no commit seen, all of it is damaged"
    );
    assert_eq!(element.current_commit(), other.current_commit());
}

#[test]
fn a_texture_shader_element_draws_its_texture_through_its_shader() {
    let mut renderer = test_renderer();
    let element = texture_element(&mut renderer, 1.0, Transform::Normal, Kind::Unspecified);
    let place = Rectangle::<i32, Physical>::new((1, 1).into(), (2, 2).into());

    let pixels = painted(&mut renderer, 4, |frame| {
        RenderElement::<GlesRenderer>::draw(
            &element,
            frame,
            element.src(),
            place,
            &[Rectangle::from_size((2, 2).into())],
            &[],
            None,
        )
        .unwrap();
    });

    // the texture is red; the shader makes it blue
    assert_eq!(pixels[4 + 1], [0, 0, 255, 255]);
    assert_eq!(pixels[(2 * 4 + 2) as usize], [0, 0, 255, 255]);
    assert_eq!(pixels[0], [0, 0, 0, 0]);
}
