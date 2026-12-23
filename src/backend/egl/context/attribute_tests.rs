// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

fn attributes(requirements: &PixelFormatRequirements) -> Vec<c_int> {
    let mut out = Vec::new();
    requirements.create_attributes(&mut out);
    out
}

fn nothing() -> PixelFormatRequirements {
    PixelFormatRequirements {
        hardware_accelerated: None,
        color_bits: None,
        float_color_buffer: false,
        alpha_bits: None,
        depth_bits: None,
        stencil_bits: None,
        multisampling: None,
    }
}

#[test]
fn no_requirement_adds_no_attribute() {
    assert!(attributes(&nothing()).is_empty());
}

#[test]
fn hardware_acceleration_asks_for_no_caveat_and_software_for_a_slow_one() {
    let hardware = attributes(&PixelFormatRequirements {
        hardware_accelerated: Some(true),
        ..nothing()
    });
    let software = attributes(&PixelFormatRequirements {
        hardware_accelerated: Some(false),
        ..nothing()
    });

    assert_eq!(
        hardware,
        [ffi::egl::CONFIG_CAVEAT as c_int, ffi::egl::NONE as c_int]
    );
    assert_eq!(
        software,
        [ffi::egl::CONFIG_CAVEAT as c_int, ffi::egl::SLOW_CONFIG as c_int]
    );
}

#[test]
fn the_color_bits_are_shared_among_the_channels_with_green_and_blue_first_to_get_the_rest() {
    let sizes = |bits| {
        let out = attributes(&PixelFormatRequirements {
            color_bits: Some(bits),
            ..nothing()
        });
        assert_eq!(out.len(), 6);
        assert_eq!(out[0], ffi::egl::RED_SIZE as c_int);
        assert_eq!(out[2], ffi::egl::GREEN_SIZE as c_int);
        assert_eq!(out[4], ffi::egl::BLUE_SIZE as c_int);
        [out[1], out[3], out[5]]
    };

    assert_eq!(sizes(24), [8, 8, 8]);
    assert_eq!(sizes(30), [10, 10, 10]);
    assert_eq!(sizes(16), [5, 6, 5]);
    assert_eq!(sizes(10), [3, 4, 3]);
    assert_eq!(sizes(11), [3, 4, 4]);
    assert_eq!(sizes(0), [0, 0, 0]);
}

#[test]
fn the_other_requirements_each_add_their_pair() {
    let all = attributes(&PixelFormatRequirements {
        hardware_accelerated: None,
        color_bits: None,
        float_color_buffer: true,
        alpha_bits: Some(8),
        depth_bits: Some(24),
        stencil_bits: Some(4),
        multisampling: Some(2),
    });

    assert_eq!(
        all,
        [
            ffi::egl::COLOR_COMPONENT_TYPE_EXT as c_int,
            ffi::egl::COLOR_COMPONENT_TYPE_FLOAT_EXT as c_int,
            ffi::egl::ALPHA_SIZE as c_int,
            8,
            ffi::egl::DEPTH_SIZE as c_int,
            24,
            ffi::egl::STENCIL_SIZE as c_int,
            4,
            ffi::egl::SAMPLES as c_int,
            2,
        ]
    );
}

#[test]
fn the_presets_are_the_ones_they_say() {
    let eight = PixelFormatRequirements::_8_bit();
    let ten = PixelFormatRequirements::_10_bit();
    let float = PixelFormatRequirements::_10f_bit();

    assert_eq!(
        (eight.color_bits, eight.alpha_bits, eight.float_color_buffer),
        (Some(24), Some(8), false)
    );
    assert_eq!(
        (ten.color_bits, ten.alpha_bits, ten.float_color_buffer),
        (Some(30), Some(2), false)
    );
    assert_eq!(
        (float.color_bits, float.alpha_bits, float.float_color_buffer),
        (Some(48), Some(16), true)
    );
    assert!([eight, ten, float].iter().all(|preset| {
        preset.hardware_accelerated == Some(true)
            && preset.depth_bits == Some(24)
            && preset.stencil_bits == Some(8)
            && preset.multisampling.is_none()
    }));
}

#[test]
fn a_priority_goes_to_its_enum_and_back_and_an_unknown_enum_is_refused() {
    for priority in [
        ContextPriority::RealTime,
        ContextPriority::High,
        ContextPriority::Medium,
        ContextPriority::Low,
    ] {
        let value = ffi::egl::types::EGLenum::from(priority);

        assert_eq!(ContextPriority::try_from(value).ok(), Some(priority));
    }
    assert!(ContextPriority::try_from(0).is_err());
    assert_eq!(ContextPriority::default(), ContextPriority::Medium);
}
