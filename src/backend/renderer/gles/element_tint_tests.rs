// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The tint of the debug flags reaches the shader of a pixel shader element

use super::element::PixelShaderElement;
use super::element_tests::{logical, painted};
use super::*;
use crate::backend::renderer::{
    DebugFlags,
    element::{Element, Kind, RenderElement},
    gles::context_activation_tests::test_renderer,
};
use crate::utils::{Physical, Rectangle};

/// Red, and green when the renderer says `tint`
const TINTED_SHADER: &str = "
precision highp float;
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
void main() {
    vec4 color = vec4(1.0, 0.0, 0.0, 1.0);
#if defined(DEBUG_FLAGS)
    if (tint == 1.0) {
        color = vec4(0.0, 1.0, 0.0, 1.0);
    }
#endif
    gl_FragColor = color * alpha;
}
";

fn pixel_with(flags: DebugFlags) -> [u8; 4] {
    let mut renderer = test_renderer();
    let program = renderer
        .compile_custom_pixel_shader(TINTED_SHADER, &[])
        .expect("a shader");
    let element = PixelShaderElement::new(
        program,
        logical(0, 0, 1, 1),
        None,
        1.0,
        Vec::new(),
        Kind::Unspecified,
    );
    renderer.set_debug_flags(flags);
    let place = Rectangle::<i32, Physical>::new((0, 0).into(), (1, 1).into());
    painted(&mut renderer, 1, |frame| {
        RenderElement::<GlesRenderer>::draw(&element, frame, element.src(), place, &[place], &[], None)
            .unwrap();
    })[0]
}

#[test]
fn the_tint_flag_gives_the_shader_a_one_and_no_flag_gives_it_a_zero() {
    assert_eq!(pixel_with(DebugFlags::empty()), [255, 0, 0, 255], "no flags");
    assert_eq!(pixel_with(DebugFlags::TINT), [0, 255, 0, 255], "tint");
}
