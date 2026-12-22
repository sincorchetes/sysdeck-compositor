// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The uniforms that tell the shader what to convert

use super::*;
use crate::backend::renderer::colorspace::ColorSpace;

const ALL: [Transfer; 4] = [Transfer::Linear, Transfer::Srgb, Transfer::Gamma22, Transfer::Pq];

fn conversion(from: ColorSpace, to: ColorSpace) -> Conversion {
    Conversion::new(from, to, 203.0).unwrap()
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
