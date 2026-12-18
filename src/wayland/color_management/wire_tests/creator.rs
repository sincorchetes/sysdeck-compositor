// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_image_description_creator_params_v1`: a client builds a description of its own

use wayland_protocols::wp::color_management::v1::server::wp_color_manager_v1::{Primaries, TransferFunction};

use super::*;

const CREATE: u16 = 0;
const SET_TF_NAMED: u16 = 1;
const SET_TF_POWER: u16 = 2;
const SET_PRIMARIES_NAMED: u16 = 3;
const SET_PRIMARIES: u16 = 4;
const SET_LUMINANCES: u16 = 5;
const SET_MASTERING_DISPLAY_PRIMARIES: u16 = 6;
const SET_MASTERING_LUMINANCE: u16 = 7;
const SET_MAX_CLL: u16 = 8;
const SET_MAX_FALL: u16 = 9;
const INCOMPLETE_SET: u32 = 0;
const ALREADY_SET: u32 = 1;
const UNSUPPORTED_FEATURE: u32 = 2;
const INVALID_TF: u32 = 3;
const INVALID_PRIMARIES_NAMED: u32 = 4;

fn new_creator(colors: &mut Colors) -> u32 {
    let creator = colors
        .client
        .make(colors.manager, CREATE_PARAMETRIC_CREATOR, &[], &[]);
    colors.client.messages();
    creator
}

/// Sets the two parameters and creates; gives the events of the new description
fn created(colors: &mut Colors, transfer: u32, primaries: u32) -> Vec<(u16, Vec<u32>)> {
    let creator = new_creator(colors);
    colors.client.send(creator, SET_TF_NAMED, &[transfer]);
    colors.client.send(creator, SET_PRIMARIES_NAMED, &[primaries]);
    let description = colors.client.make(creator, CREATE, &[], &[]);
    let events = colors.events(description);
    assert!(colors.client.protocol_error().is_none());
    events
}

#[test]
fn a_complete_description_is_ready_with_the_identity_of_what_was_asked() {
    let mut colors = Colors::new();
    let events = created(&mut colors, GAMMA22, PRIMARIES_SRGB);
    let expected = ImageDescription::named(Primaries::Srgb, TransferFunction::Gamma22);
    assert_eq!(events, vec![Colors::ready_event(2, &expected)]);
}

#[test]
fn the_old_name_of_the_srgb_curve_is_the_same_description_as_the_new_one() {
    let mut colors = Colors::new();
    let old = created(&mut colors, SRGB_V1, PRIMARIES_SRGB);
    let new = created(&mut colors, COMPOUND_POWER_24, PRIMARIES_SRGB);
    assert_eq!(old, new);
    assert_eq!(old[0].0, READY2);
}

#[test]
fn a_client_of_version_one_is_told_the_short_identity() {
    let (mut colors, _) = Colors::at_version(1);
    let events = created(&mut colors, GAMMA22, PRIMARIES_SRGB);
    let expected = ImageDescription::named(Primaries::Srgb, TransferFunction::Gamma22);
    assert_eq!(events, vec![Colors::ready_event(1, &expected)]);
}

#[test]
fn a_description_needs_both_the_transfer_function_and_the_primaries() {
    for (transfer, primaries) in [(false, false), (true, false), (false, true)] {
        let mut colors = Colors::new();
        let creator = new_creator(&mut colors);
        if transfer {
            colors.client.send(creator, SET_TF_NAMED, &[GAMMA22]);
        }
        if primaries {
            colors
                .client
                .send(creator, SET_PRIMARIES_NAMED, &[PRIMARIES_SRGB]);
        }
        colors.client.make(creator, CREATE, &[], &[]);
        assert_eq!(
            colors.client.protocol_error(),
            Some((creator, INCOMPLETE_SET)),
            "{transfer} {primaries}"
        );
    }
}

#[test]
fn a_transfer_function_that_is_not_offered_is_an_invalid_tf() {
    for transfer in [PQ, 0, 999] {
        let mut colors = Colors::new();
        let creator = new_creator(&mut colors);
        colors.client.send(creator, SET_TF_NAMED, &[transfer]);
        assert_eq!(
            colors.client.protocol_error(),
            Some((creator, INVALID_TF)),
            "{transfer}"
        );
    }
}

#[test]
fn primaries_that_are_not_offered_are_invalid() {
    for primaries in [PRIMARIES_BT2020, 0, 999] {
        let mut colors = Colors::new();
        let creator = new_creator(&mut colors);
        colors.client.send(creator, SET_PRIMARIES_NAMED, &[primaries]);
        assert_eq!(
            colors.client.protocol_error(),
            Some((creator, INVALID_PRIMARIES_NAMED)),
            "{primaries}"
        );
    }
}

#[test]
fn each_parameter_can_be_set_only_once() {
    let mut colors = Colors::new();
    let creator = new_creator(&mut colors);
    colors.client.send(creator, SET_TF_NAMED, &[GAMMA22]);
    colors
        .client
        .send(creator, SET_PRIMARIES_NAMED, &[PRIMARIES_SRGB]);
    assert!(colors.client.protocol_error().is_none());
    colors
        .client
        .send(creator, SET_PRIMARIES_NAMED, &[PRIMARIES_SRGB]);
    assert_eq!(colors.client.protocol_error(), Some((creator, ALREADY_SET)));

    let mut colors = Colors::new();
    let creator = new_creator(&mut colors);
    colors.client.send(creator, SET_TF_NAMED, &[GAMMA22]);
    colors.client.send(creator, SET_TF_NAMED, &[COMPOUND_POWER_24]);
    assert_eq!(colors.client.protocol_error(), Some((creator, ALREADY_SET)));
}

#[test]
fn the_parameters_a_compositor_cannot_honor_are_unsupported_features() {
    let requests: [(u16, &[u32]); 7] = [
        (SET_TF_POWER, &[22_000]),
        (SET_PRIMARIES, &[1, 2, 3, 4, 5, 6, 7, 8]),
        (SET_LUMINANCES, &[1, 2, 3]),
        (SET_MASTERING_DISPLAY_PRIMARIES, &[1, 2, 3, 4, 5, 6, 7, 8]),
        (SET_MASTERING_LUMINANCE, &[1, 2]),
        (SET_MAX_CLL, &[100]),
        (SET_MAX_FALL, &[100]),
    ];
    for (opcode, words) in requests {
        let mut colors = Colors::new();
        let creator = new_creator(&mut colors);
        colors.client.send(creator, opcode, words);
        assert_eq!(
            colors.client.protocol_error(),
            Some((creator, UNSUPPORTED_FEATURE)),
            "{opcode}"
        );
    }
}
