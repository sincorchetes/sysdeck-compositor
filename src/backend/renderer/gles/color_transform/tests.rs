// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The shader that converts colors gives what `Conversion::apply` gives

use super::*;
use crate::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Color32F, ExportMem, Frame, Offscreen, Renderer,
            colorspace::{ColorSpace, Primaries},
            gles::context_activation_tests::test_renderer,
        },
    },
    utils::{Buffer as BufferCoord, Physical, Rectangle, Size, Transform},
};

const ALL: [Transfer; 4] = [Transfer::Linear, Transfer::Srgb, Transfer::Gamma22, Transfer::Pq];

fn space(primaries: Primaries, transfer: Transfer) -> ColorSpace {
    ColorSpace { primaries, transfer }
}

fn conversion(from: ColorSpace, to: ColorSpace) -> Conversion {
    Conversion::new(from, to, 203.0).unwrap()
}

/// A half precision float, as the renderer reads it back
fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * fraction * 2f32.powi(-24),
        31 => sign * f32::INFINITY,
        _ => sign * (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    }
}

/// Renders one pixel of premultiplied bytes with the shader, `None` if the device cannot render to
/// half floats
fn render(
    renderer: &mut GlesRenderer,
    conversion: &Conversion,
    bytes: [u8; 4],
    format: Fourcc,
    alpha: f32,
) -> Option<[f32; 4]> {
    let program = renderer.compile_color_transform_shader().unwrap();
    let texture = renderer
        .import_memory(&bytes, format, Size::from((1, 1)), false)
        .unwrap();
    let size = Size::<i32, BufferCoord>::from((1, 1));
    let Ok(mut target) = Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr16161616f, size)
    else {
        eprintln!("skipping: this device cannot render to half floats");
        return None;
    };
    {
        let mut framebuffer = renderer.bind(&mut target).unwrap();
        let area = Rectangle::<i32, Physical>::from_size((1, 1).into());
        let mut frame = renderer
            .render(&mut framebuffer, (1, 1).into(), Transform::Normal)
            .unwrap();
        frame.clear(Color32F::TRANSPARENT, &[area]).unwrap();
        frame
            .render_texture_from_to(
                &texture,
                Rectangle::<f64, BufferCoord>::from_size((1.0, 1.0).into()),
                area,
                &[area],
                &[],
                Transform::Normal,
                alpha,
                Some(&program),
                &color_transform_uniforms(conversion),
            )
            .unwrap();
        let sync = frame.finish().unwrap();
        renderer.wait(&sync).unwrap();
    }
    let mapping = renderer
        .copy_texture(&target, Rectangle::from_size(size), Fourcc::Abgr16161616f)
        .unwrap();
    let data = renderer.map_texture(&mapping).unwrap();
    let mut pixel = [0.0; 4];
    for (channel, bytes) in pixel.iter_mut().zip(data.chunks_exact(2)) {
        *channel = half(u16::from_le_bytes([bytes[0], bytes[1]]));
    }
    Some(pixel)
}

fn assert_close(actual: [f32; 4], expected: [f32; 4], tolerance: f32, what: &str) {
    assert_close_by(actual, expected, tolerance, 2e-3, what);
}

/// `relative`: half floats keep about three digits, so what is big is allowed to be off by more
fn assert_close_by(actual: [f32; 4], expected: [f32; 4], tolerance: f32, relative: f32, what: &str) {
    for (a, e) in actual.iter().zip(expected) {
        let allowed = tolerance + relative * e.abs();
        assert!((a - e).abs() <= allowed, "{what}: {actual:?} is not {expected:?}");
    }
}

const COLORS: [[u8; 3]; 7] = [
    [0, 0, 0],
    [255, 255, 255],
    [128, 128, 128],
    [255, 0, 0],
    [0, 255, 0],
    [16, 64, 200],
    [250, 180, 30],
];

/// What `Conversion::apply` gives for opaque bytes
fn expected(conversion: &Conversion, [r, g, b]: [u8; 3]) -> [f32; 4] {
    let [r, g, b] = conversion.apply([r, g, b].map(|byte| f32::from(byte) / 255.0));
    [r, g, b, 1.0]
}

#[test]
fn opaque_colors_come_out_as_the_reference_says_for_every_pair_of_transfer_functions() {
    let mut renderer = test_renderer();
    for from in ALL {
        for to in ALL {
            let conversion = conversion(space(Primaries::SRGB, from), space(Primaries::BT2020, to));
            for color in COLORS {
                let bytes = [color[0], color[1], color[2], 255];
                let Some(pixel) = render(&mut renderer, &conversion, bytes, Fourcc::Abgr8888, 1.0) else {
                    return;
                };
                // PQ is steep near black; decoding it loses precision near its peak (see below)
                let relative = if from == Transfer::Pq { 6e-3 } else { 2e-3 };
                assert_close_by(
                    pixel,
                    expected(&conversion, color),
                    6e-3,
                    relative,
                    &format!("{from:?} to {to:?} {color:?}"),
                );
            }
        }
    }
}

#[test]
fn srgb_to_hdr10_puts_the_white_at_the_chosen_luminance() {
    let mut renderer = test_renderer();
    let conversion = conversion(ColorSpace::SRGB, ColorSpace::HDR10);
    let Some(white) = render(&mut renderer, &conversion, [255; 4], Fourcc::Abgr8888, 1.0) else {
        return;
    };
    assert_close(white, [0.581, 0.581, 0.581, 1.0], 4e-3, "white at 203 nits");
}

#[test]
fn black_is_exactly_black_in_pq() {
    let mut renderer = test_renderer();
    let conversion = conversion(ColorSpace::SRGB, ColorSpace::HDR10);
    let Some(black) = render(&mut renderer, &conversion, [0, 0, 0, 255], Fourcc::Abgr8888, 1.0) else {
        return;
    };
    assert_eq!(black, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn what_the_output_cannot_show_is_cut_in_the_shader_as_in_the_reference() {
    let mut renderer = test_renderer();
    let conversion = conversion(ColorSpace::HDR10, ColorSpace::SRGB);
    // the green of BT.2020 is outside sRGB: red and blue come out black
    let Some(pixel) = render(
        &mut renderer,
        &conversion,
        [0, 200, 0, 255],
        Fourcc::Abgr8888,
        1.0,
    ) else {
        return;
    };
    assert_eq!((pixel[0], pixel[2]), (0.0, 0.0));
    assert_close(pixel, expected(&conversion, [0, 200, 0]), 6e-3, "out of gamut");
}

#[test]
fn a_translucent_texture_is_converted_without_its_alpha_and_premultiplied_again() {
    let mut renderer = test_renderer();
    let conversion = conversion(ColorSpace::SRGB, ColorSpace::HDR10);
    // premultiplied: the color is (128, 64, 32) / 0.5 = (255, 128, 64) with an alpha of 128 / 255
    let bytes = [128, 64, 32, 128];
    let alpha = 128.0 / 255.0;
    let Some(pixel) = render(&mut renderer, &conversion, bytes, Fourcc::Abgr8888, 1.0) else {
        return;
    };
    let straight = conversion.apply([128.0 / 255.0 / alpha, 64.0 / 255.0 / alpha, 32.0 / 255.0 / alpha]);
    assert_close(
        pixel,
        [
            straight[0] * alpha,
            straight[1] * alpha,
            straight[2] * alpha,
            alpha,
        ],
        6e-3,
        "premultiplied",
    );

    let Some(faded) = render(&mut renderer, &conversion, bytes, Fourcc::Abgr8888, 0.5) else {
        return;
    };
    assert_close(
        faded,
        pixel.map(|v| v * 0.5),
        4e-3,
        "half of the alpha of the element",
    );
}

#[test]
fn a_texture_with_no_alpha_channel_is_opaque() {
    let mut renderer = test_renderer();
    let conversion = conversion(ColorSpace::SRGB, ColorSpace::HDR10);
    let Some(pixel) = render(
        &mut renderer,
        &conversion,
        [200, 100, 50, 7],
        Fourcc::Xbgr8888,
        1.0,
    ) else {
        return;
    };
    assert_close(pixel, expected(&conversion, [200, 100, 50]), 6e-3, "no alpha");
}

#[test]
fn the_uniforms_carry_the_matrix_by_columns_and_the_codes_of_the_transfer_functions() {
    let conversion = conversion(ColorSpace::SRGB, ColorSpace::HDR10);
    let matrix = conversion.matrix();
    let uniforms = color_transform_uniforms(&conversion);
    let by_name = |name: &str| &uniforms.iter().find(|u| u.name == name).unwrap().value;

    let UniformValue::Matrix3x3 { matrices, transpose } = by_name(MATRIX) else {
        panic!("the matrix is a 3x3");
    };
    assert!(!transpose, "GLES 2 does not transpose");
    let [columns] = matrices.as_slice() else {
        panic!("one matrix");
    };
    for row in 0..3 {
        for column in 0..3 {
            assert_eq!(
                columns[column * 3 + row],
                matrix[row][column],
                "[{row}][{column}]"
            );
        }
    }
    assert_eq!(by_name(SRC_TRANSFER), &UniformValue::_1i(1));
    assert_eq!(by_name(DST_TRANSFER), &UniformValue::_1i(3));
    assert_eq!(by_name(SRC_NITS_PER_UNIT), &UniformValue::_1f(203.0));
    assert_eq!(by_name(DST_NITS_PER_UNIT), &UniformValue::_1f(10_000.0));
    assert_eq!(uniforms.len(), 5);
}

#[test]
fn every_transfer_function_has_its_own_code() {
    let codes: Vec<i32> = ALL.iter().map(|t| shader_code(*t)).collect();
    assert_eq!(codes, [0, 1, 2, 3]);
}

/// The PQ decoding is ill-conditioned near its peak: the denominator goes to 0, so a `pow` that is
/// off by 6e-6 (what the software device does) is 0.5% of the light at the code 250 of 255
#[test]
fn the_decoding_of_pq_is_exact_at_the_ends_and_within_half_a_percent_up_to_the_peak() {
    let mut renderer = test_renderer();
    let c = conversion(
        space(Primaries::BT2020, Transfer::Pq),
        space(Primaries::BT2020, Transfer::Linear),
    );
    for (code, relative) in [
        (64u8, 1e-3),
        (128, 1e-3),
        (192, 2e-3),
        (224, 2e-3),
        (240, 5e-3),
        (250, 6e-3),
    ] {
        let Some(gpu) = render(&mut renderer, &c, [code, code, code, 255], Fourcc::Abgr8888, 1.0) else {
            return;
        };
        let cpu = c.apply([f32::from(code) / 255.0; 3])[0];
        assert!(
            (gpu[0] - cpu).abs() <= cpu * relative,
            "code {code}: {} is not {cpu}",
            gpu[0]
        );
    }
    let ends =
        [0u8, 255].map(|code| render(&mut renderer, &c, [code, code, code, 255], Fourcc::Abgr8888, 1.0));
    if let [Some(black), Some(peak)] = ends {
        assert_eq!(black[0], 0.0);
        assert!((peak[0] - 10_000.0 / 203.0).abs() < 0.1, "{}", peak[0]);
    }
}
