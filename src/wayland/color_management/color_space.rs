// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! From an image description to what a renderer can do with it

use wayland_protocols::wp::color_management::v1::server::wp_color_manager_v1::{Primaries, TransferFunction};

use super::ImageDescription;
use crate::backend::renderer::colorspace::{
    ColorSpace, Conversion, Primaries as RendererPrimaries, Transfer,
};

impl ImageDescription {
    /// The color space of the description, `None` if the renderer cannot work with it
    ///
    /// The renderer knows the primaries of sRGB, BT.2020 and Display P3 (named, as the protocol names
    /// them), and the transfer functions sRGB (both names of it), gamma 2.2, linear and PQ.
    pub fn color_space(&self) -> Option<ColorSpace> {
        let primaries = match self.named_primaries? {
            Primaries::Srgb => RendererPrimaries::SRGB,
            Primaries::Bt2020 => RendererPrimaries::BT2020,
            Primaries::DisplayP3 => RendererPrimaries::DISPLAY_P3,
            _ => return None,
        };
        let transfer = match self.transfer {
            TransferFunction::CompoundPower24 | TransferFunction::Srgb => Transfer::Srgb,
            TransferFunction::Gamma22 => Transfer::Gamma22,
            TransferFunction::ExtLinear => Transfer::Linear,
            TransferFunction::St2084Pq => Transfer::Pq,
            _ => return None,
        };
        Some(ColorSpace { primaries, transfer })
    }

    /// What it takes to show content of this description on an output of the description `output`
    ///
    /// `None` if the renderer cannot work with either of them. The white of the content is shown as
    /// the white of the output: the reference white of the description that uses PQ, which counts in
    /// absolute luminance, is the unit of the light of the other (SDR) one.
    pub fn conversion_to(&self, output: &ImageDescription) -> Option<Conversion> {
        let (from, to) = (self.color_space()?, output.color_space()?);
        let pq = [self, output]
            .into_iter()
            .find(|description| description.transfer == TransferFunction::St2084Pq);
        let white = pq.unwrap_or(self).luminance.reference;
        Conversion::new(from, to, white as f32)
    }
}

#[cfg(test)]
mod tests;
