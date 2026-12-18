// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The image description a compositor gives to an output or a surface

use std::hash::{Hash, Hasher};

use siphasher::sip::SipHasher13;
use wayland_protocols::wp::color_management::v1::server::{
    wp_color_manager_v1::{Primaries, TransferFunction},
    wp_image_description_info_v1::WpImageDescriptionInfoV1,
};

/// Chromaticities of the three primaries and of the white point, as CIE 1931 xy
/// multiplied by 1 000 000, the unit of the protocol: red, green, blue, white.
pub type Chromaticities = [[i32; 2]; 4];

/// Luminance range and reference white of an image description
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Luminance {
    /// Lowest luminance, in units of 0.0001 cd/m²
    pub min: u32,
    /// Highest luminance, in cd/m²
    pub max: u32,
    /// Luminance of the reference white, in cd/m²
    pub reference: u32,
}

impl Luminance {
    /// The luminance the protocol assumes for sRGB content
    pub const SRGB: Luminance = Luminance {
        min: 2000,
        max: 80,
        reference: 80,
    };
}

/// An image description: how the pixels of a surface are encoded, or how an output shows them
///
/// It is plain data, with no color transformation of its own. Which descriptions a
/// compositor can honor is for the compositor to decide, and it says so through
/// [`Supported`](super::Supported).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageDescription {
    /// Chromaticities of the primaries and of the white point
    pub chromaticities: Chromaticities,
    /// The name of the primaries when they are a standard set
    pub named_primaries: Option<Primaries>,
    /// The transfer function
    pub transfer: TransferFunction,
    /// The luminance range and the reference white
    pub luminance: Luminance,
}

impl Hash for ImageDescription {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.chromaticities.hash(state);
        self.named_primaries.map(|name| name as u32).hash(state);
        (self.transfer as u32).hash(state);
        self.luminance.hash(state);
    }
}

impl ImageDescription {
    /// sRGB: the primaries of BT.709, the sRGB curve, 80 cd/m²
    pub fn srgb() -> Self {
        Self::named(Primaries::Srgb, TransferFunction::CompoundPower24)
    }

    /// A description made of a standard set of primaries and a named transfer function
    ///
    /// The chromaticities of a set that is not in the table of this module are zero;
    /// do not advertise such a set as supported.
    pub fn named(primaries: Primaries, transfer: TransferFunction) -> Self {
        Self {
            chromaticities: named_chromaticities(primaries).unwrap_or_default(),
            named_primaries: Some(primaries),
            transfer,
            luminance: Luminance::SRGB,
        }
    }

    /// The 64-bit identity of the description
    ///
    /// Equal descriptions have equal identities and it is never zero, as the protocol requires.
    pub fn identity(&self) -> u64 {
        let mut hasher = SipHasher13::new();
        self.hash(&mut hasher);
        hasher.finish().max(1)
    }

    /// The identity the clients of version 1 get: the protocol only gives them 32 bits
    pub(crate) fn identity_32(&self) -> u32 {
        let identity = self.identity();
        ((identity >> 32) as u32 ^ identity as u32).max(1)
    }

    /// Sends everything this description says, the way `get_information` asks for it
    pub(crate) fn describe(&self, info: &WpImageDescriptionInfoV1, version: u32) {
        let [[r_x, r_y], [g_x, g_y], [b_x, b_y], [w_x, w_y]] = self.chromaticities;
        info.primaries(r_x, r_y, g_x, g_y, b_x, b_y, w_x, w_y);
        if let Some(name) = self.named_primaries {
            info.primaries_named(name);
        }
        info.tf_named(transfer_for_version(self.transfer, version));
        info.luminances(self.luminance.min, self.luminance.max, self.luminance.reference);
        info.done();
    }
}

/// What a client of the given version calls the transfer function
///
/// Version 2 replaced the sRGB function of version 1 by the compound power one.
pub(crate) fn transfer_for_version(transfer: TransferFunction, version: u32) -> TransferFunction {
    match transfer {
        TransferFunction::CompoundPower24 if version < 2 => TransferFunction::Srgb,
        TransferFunction::Srgb if version >= 2 => TransferFunction::CompoundPower24,
        other => other,
    }
}

/// The chromaticities of a standard set of primaries, when this module knows them
pub fn named_chromaticities(primaries: Primaries) -> Option<Chromaticities> {
    let table = match primaries {
        Primaries::Srgb => [
            [640_000, 330_000],
            [300_000, 600_000],
            [150_000, 60_000],
            [312_700, 329_000],
        ],
        Primaries::Bt2020 => [
            [708_000, 292_000],
            [170_000, 797_000],
            [131_000, 46_000],
            [312_700, 329_000],
        ],
        Primaries::DisplayP3 => [
            [680_000, 320_000],
            [265_000, 690_000],
            [150_000, 60_000],
            [312_700, 329_000],
        ],
        Primaries::DciP3 => [
            [680_000, 320_000],
            [265_000, 690_000],
            [150_000, 60_000],
            [314_000, 351_000],
        ],
        Primaries::AdobeRgb => [
            [640_000, 330_000],
            [210_000, 710_000],
            [150_000, 60_000],
            [312_700, 329_000],
        ],
        _ => return None,
    };
    Some(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_descriptions_share_their_identity() {
        assert_eq!(
            ImageDescription::srgb().identity(),
            ImageDescription::srgb().identity()
        );
    }

    #[test]
    fn different_descriptions_have_different_identities() {
        let mut other = ImageDescription::srgb();
        other.luminance.max = 203;
        assert_ne!(ImageDescription::srgb().identity(), other.identity());
    }

    #[test]
    fn identity_is_never_zero() {
        assert_ne!(ImageDescription::srgb().identity(), 0);
        assert_ne!(ImageDescription::srgb().identity_32(), 0);
    }

    #[test]
    fn version_one_calls_the_srgb_curve_by_its_old_name() {
        assert_eq!(
            transfer_for_version(TransferFunction::CompoundPower24, 1),
            TransferFunction::Srgb
        );
        assert_eq!(
            transfer_for_version(TransferFunction::Srgb, 2),
            TransferFunction::CompoundPower24
        );
        assert_eq!(
            transfer_for_version(TransferFunction::Gamma22, 1),
            TransferFunction::Gamma22
        );
    }

    #[test]
    fn srgb_primaries_are_the_ones_of_bt709() {
        assert_eq!(
            named_chromaticities(Primaries::Srgb),
            Some([
                [640_000, 330_000],
                [300_000, 600_000],
                [150_000, 60_000],
                [312_700, 329_000]
            ])
        );
        assert_eq!(named_chromaticities(Primaries::Ntsc), None);
    }

    #[test]
    fn the_short_identity_folds_the_two_halves_of_the_long_one() {
        let description = ImageDescription::srgb();
        let identity = description.identity();
        assert_eq!(
            description.identity_32(),
            ((identity >> 32) as u32 ^ identity as u32).max(1)
        );
        assert_ne!(description.identity_32(), 1);
    }

    #[test]
    fn version_one_keeps_the_srgb_curve_of_its_name() {
        assert_eq!(
            transfer_for_version(TransferFunction::Srgb, 1),
            TransferFunction::Srgb
        );
        assert_eq!(
            transfer_for_version(TransferFunction::CompoundPower24, 2),
            TransferFunction::CompoundPower24
        );
    }

    #[test]
    fn every_standard_set_of_primaries_has_its_own_chromaticities() {
        let table = [
            (
                Primaries::Bt2020,
                [
                    [708_000, 292_000],
                    [170_000, 797_000],
                    [131_000, 46_000],
                    [312_700, 329_000],
                ],
            ),
            (
                Primaries::DisplayP3,
                [
                    [680_000, 320_000],
                    [265_000, 690_000],
                    [150_000, 60_000],
                    [312_700, 329_000],
                ],
            ),
            (
                Primaries::DciP3,
                [
                    [680_000, 320_000],
                    [265_000, 690_000],
                    [150_000, 60_000],
                    [314_000, 351_000],
                ],
            ),
            (
                Primaries::AdobeRgb,
                [
                    [640_000, 330_000],
                    [210_000, 710_000],
                    [150_000, 60_000],
                    [312_700, 329_000],
                ],
            ),
        ];
        for (primaries, chromaticities) in table {
            assert_eq!(
                named_chromaticities(primaries),
                Some(chromaticities),
                "{primaries:?}"
            );
        }
    }

    #[test]
    fn a_description_object_knows_what_it_describes_unless_it_failed() {
        use crate::wayland::color_management::ImageDescriptionData;
        let ready = ImageDescriptionData::ready(ImageDescription::srgb(), false);
        assert_eq!(ready.description().map(|d| **d), Some(ImageDescription::srgb()));
        assert!(ImageDescriptionData::failed().description().is_none());
    }
}
