// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A texture shader that turns the colors of a texture into those of the output
//!
//! A surface of a client is sRGB; an output that gets HDR wants BT.2020 with PQ. The shader does what
//! [`Conversion::apply`] does, and the tests render with it and compare. Nothing changes for a
//! renderer that does not use it: the shaders of the renderer are the same.

use super::*;
use crate::backend::renderer::colorspace::{Conversion, Transfer};

const MATRIX: &str = "color_matrix";
const SRC_TRANSFER: &str = "src_transfer";
const DST_TRANSFER: &str = "dst_transfer";
const SRC_NITS_PER_UNIT: &str = "src_nits_per_unit";
const DST_NITS_PER_UNIT: &str = "dst_nits_per_unit";

impl GlesRenderer {
    /// Compile the texture shader that converts colors, to render with [`GlesFrame::render_texture_from_to`]
    ///
    /// The uniforms that say what to convert come from [`color_transform_uniforms`] and have to be passed on
    /// every draw. The textures are premultiplied, and so is the result.
    pub fn compile_color_transform_shader(&mut self) -> Result<GlesTexProgram, GlesError> {
        let uniforms = [
            UniformName::new(MATRIX, UniformType::Matrix3x3),
            UniformName::new(SRC_TRANSFER, UniformType::_1i),
            UniformName::new(DST_TRANSFER, UniformType::_1i),
            UniformName::new(SRC_NITS_PER_UNIT, UniformType::_1f),
            UniformName::new(DST_NITS_PER_UNIT, UniformType::_1f),
        ];
        self.compile_custom_texture_shader(shaders::FRAGMENT_SHADER_COLOR_TRANSFORM, &uniforms)
    }
}

/// The uniforms that make the shader of [`GlesRenderer::compile_color_transform_shader`] do `conversion`
pub fn color_transform_uniforms(conversion: &Conversion) -> Vec<Uniform<'static>> {
    // the rows of the matrix are the channels of the result; GL wants the columns
    let matrix = conversion.matrix();
    let columns: [f32; 9] = std::array::from_fn(|n| matrix[n % 3][n / 3]);
    let (source, destination) = (conversion.source(), conversion.destination());
    vec![
        Uniform::new(
            MATRIX,
            UniformValue::Matrix3x3 {
                matrices: vec![columns],
                transpose: false,
            },
        ),
        Uniform::new(SRC_TRANSFER, shader_code(source.transfer)),
        Uniform::new(DST_TRANSFER, shader_code(destination.transfer)),
        Uniform::new(SRC_NITS_PER_UNIT, conversion.nits_per_unit(source)),
        Uniform::new(DST_NITS_PER_UNIT, conversion.nits_per_unit(destination)),
    ]
}

/// The number that the shader gives to a transfer function
fn shader_code(transfer: Transfer) -> i32 {
    match transfer {
        Transfer::Linear => 0,
        Transfer::Srgb => 1,
        Transfer::Gamma22 => 2,
        Transfer::Pq => 3,
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod uniform_tests;
