// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A compositor that offers HDR10, seen by a client

use super::*;
use crate::wayland::{color_management::ColorSurfaceCachedState, compositor::with_states};

const SUPPORTED_TF_NAMED: u16 = 2;
const SUPPORTED_PRIMARIES_NAMED: u16 = 3;
const CREATE: u16 = 0;
const SET_TF_NAMED: u16 = 1;
const SET_PRIMARIES_NAMED: u16 = 3;
const GET_INFORMATION: u16 = 1;
const SET_IMAGE_DESCRIPTION: u16 = 1;
const COMMIT: u16 = 6;
const PRIMARIES: u16 = 2;
const PRIMARIES_NAMED: u16 = 3;
const TF_NAMED: u16 = 5;
const LUMINANCES: u16 = 6;
const INFO_DONE: u16 = 0;
const INVALID_TF: u32 = 3;
const HLG: u32 = 13;
const PERCEPTUAL: u32 = 0;

/// A client of a compositor that offered HDR10 before the client bound the manager
fn hdr_colors() -> (Colors, Vec<(u16, Vec<u32>)>) {
    let mut client = FuzzClient::new();
    client.messages();
    client.offer_hdr();
    let manager = client.bind_global_at("wp_color_manager_v1", 2);
    let announced = events_in(&client.messages(), manager);
    (Colors { client, manager }, announced)
}

/// The description a client makes of BT.2020 with the perceptual quantizer
fn hdr10_made_by(colors: &mut Colors) -> u32 {
    let creator = colors
        .client
        .make(colors.manager, CREATE_PARAMETRIC_CREATOR, &[], &[]);
    colors.client.send(creator, SET_TF_NAMED, &[PQ]);
    colors
        .client
        .send(creator, SET_PRIMARIES_NAMED, &[PRIMARIES_BT2020]);
    let description = colors.client.make(creator, CREATE, &[], &[]);
    colors.client.messages();
    description
}

#[test]
fn a_manager_bound_before_hdr_was_offered_is_not_told_about_it() {
    let mut client = FuzzClient::new();
    client.messages();
    let manager = client.bind_global_at("wp_color_manager_v1", 2);
    let before = events_in(&client.messages(), manager);
    client.offer_hdr();

    assert!(!before.contains(&(SUPPORTED_TF_NAMED, vec![PQ])));
    assert!(!before.contains(&(SUPPORTED_PRIMARIES_NAMED, vec![PRIMARIES_BT2020])));
}

#[test]
fn a_manager_bound_after_hdr_was_offered_is_told_about_pq_and_bt2020() {
    let (_, announced) = hdr_colors();
    assert!(
        announced.contains(&(SUPPORTED_TF_NAMED, vec![PQ])),
        "{announced:?}"
    );
    assert!(
        announced.contains(&(SUPPORTED_PRIMARIES_NAMED, vec![PRIMARIES_BT2020])),
        "{announced:?}"
    );
    assert!(announced.contains(&(SUPPORTED_TF_NAMED, vec![COMPOUND_POWER_24])));
    assert!(announced.contains(&(SUPPORTED_PRIMARIES_NAMED, vec![PRIMARIES_SRGB])));
}

#[test]
fn a_client_may_describe_its_content_as_hdr10() {
    let (mut colors, _) = hdr_colors();
    let creator = colors
        .client
        .make(colors.manager, CREATE_PARAMETRIC_CREATOR, &[], &[]);
    colors.client.send(creator, SET_TF_NAMED, &[PQ]);
    colors
        .client
        .send(creator, SET_PRIMARIES_NAMED, &[PRIMARIES_BT2020]);
    let description = colors.client.make(creator, CREATE, &[], &[]);
    let events = colors.events(description);
    assert!(colors.client.protocol_error().is_none());
    assert_eq!(events, vec![Colors::ready_event(2, &ImageDescription::hdr10())]);
}

#[test]
fn what_is_not_offered_is_still_refused_when_hdr_is() {
    let (mut colors, _) = hdr_colors();
    let creator = colors
        .client
        .make(colors.manager, CREATE_PARAMETRIC_CREATOR, &[], &[]);
    colors.client.send(creator, SET_TF_NAMED, &[HLG]);
    assert_eq!(colors.client.protocol_error(), Some((creator, INVALID_TF)));
}

#[test]
fn the_output_of_an_hdr_compositor_says_it_is_hdr10_with_the_luminance_of_pq() {
    let (mut colors, _) = hdr_colors();
    let description = colors.output_description();
    let info = colors.client.make(description, GET_INFORMATION, &[], &[]);
    colors.client.flush_color_information();
    assert_eq!(
        colors.events(info),
        vec![
            (
                PRIMARIES,
                vec![
                    708_000, 292_000, 170_000, 797_000, 131_000, 46_000, 312_700, 329_000
                ]
            ),
            (PRIMARIES_NAMED, vec![PRIMARIES_BT2020]),
            (TF_NAMED, vec![PQ]),
            (LUMINANCES, vec![50, 10_000, 203]),
            (INFO_DONE, vec![]),
        ]
    );
}

#[test]
fn hdr_content_set_on_a_surface_reaches_the_compositor_and_becomes_a_conversion() {
    let (mut colors, _) = hdr_colors();
    let surface = colors.client.new_surface();
    let color = colors.client.make(colors.manager, GET_SURFACE, &[], &[surface]);
    let description = hdr10_made_by(&mut colors);
    colors
        .client
        .send(color, SET_IMAGE_DESCRIPTION, &[description, PERCEPTUAL]);
    colors.client.send(surface, COMMIT, &[]);
    assert!(colors.client.protocol_error().is_none());

    let server_surface = colors.client.server_surface(surface);
    let described = with_states(&server_surface, |states| {
        let mut guard = states.cached_state.get::<ColorSurfaceCachedState>();
        guard.current().description().copied()
    })
    .expect("the description was committed");
    assert_eq!(described, ImageDescription::hdr10());

    // on an SDR output the white of the content (203 cd/m²) is the white of the screen
    let to_sdr = described.conversion_to(&ImageDescription::srgb()).unwrap();
    assert_eq!(to_sdr.sdr_white_nits(), 203.0);
    // and on an HDR output nothing changes
    let to_hdr = described.conversion_to(&ImageDescription::hdr10()).unwrap();
    let out = to_hdr.apply([0.5, 0.25, 0.75]);
    assert!(
        out.iter()
            .zip([0.5, 0.25, 0.75])
            .all(|(a, b)| (a - b).abs() < 2e-4),
        "{out:?}"
    );
}
