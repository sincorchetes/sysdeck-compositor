// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the manager announces, and its own requests

use super::*;

const SUPPORTED_INTENT: u16 = 0;
const SUPPORTED_FEATURE: u16 = 1;
const SUPPORTED_TF_NAMED: u16 = 2;
const SUPPORTED_PRIMARIES_NAMED: u16 = 3;
const MANAGER_DONE: u16 = 4;
const MANAGER_DESTROY: u16 = 0;
const SURFACE_OBJECT_DESTROY: u16 = 0;
const GET_INFORMATION: u16 = 1;
const UNSUPPORTED_FEATURE: u32 = 0;
const SURFACE_EXISTS: u32 = 1;
const NO_INFORMATION: u32 = 1;
const PRIMARIES: u16 = 2;
const PRIMARIES_NAMED: u16 = 3;
const TF_NAMED: u16 = 5;
const LUMINANCES: u16 = 6;
const INFO_DONE: u16 = 0;

#[test]
fn the_bind_announces_what_the_compositor_can_honor_and_then_done() {
    let (_, announced) = Colors::at_version(2);
    assert_eq!(
        announced,
        vec![
            (SUPPORTED_INTENT, vec![0]),
            (SUPPORTED_FEATURE, vec![1]),
            (SUPPORTED_TF_NAMED, vec![GAMMA22]),
            (SUPPORTED_TF_NAMED, vec![COMPOUND_POWER_24]),
            (SUPPORTED_PRIMARIES_NAMED, vec![PRIMARIES_SRGB]),
            (MANAGER_DONE, vec![]),
        ]
    );
}

#[test]
fn a_client_of_version_one_is_told_the_old_name_of_the_srgb_curve() {
    let (_, announced) = Colors::at_version(1);
    assert!(announced.contains(&(SUPPORTED_TF_NAMED, vec![SRGB_V1])));
    assert!(!announced.contains(&(SUPPORTED_TF_NAMED, vec![COMPOUND_POWER_24])));
}

#[test]
fn a_second_color_object_for_the_same_surface_is_an_error_of_the_manager() {
    let mut colors = Colors::new();
    let surface = colors.client.new_surface();
    colors.client.make(colors.manager, GET_SURFACE, &[], &[surface]);
    assert!(colors.client.protocol_error().is_none());
    colors.client.make(colors.manager, GET_SURFACE, &[], &[surface]);
    assert_eq!(
        colors.client.protocol_error(),
        Some((colors.manager, SURFACE_EXISTS))
    );
}

#[test]
fn a_color_object_is_allowed_again_after_the_first_is_destroyed() {
    let mut colors = Colors::new();
    let surface = colors.client.new_surface();
    let first = colors.client.make(colors.manager, GET_SURFACE, &[], &[surface]);
    colors.client.send(first, SURFACE_OBJECT_DESTROY, &[]);
    colors.client.make(colors.manager, GET_SURFACE, &[], &[surface]);
    assert!(colors.client.protocol_error().is_none());
}

#[test]
fn two_surfaces_each_have_a_color_object() {
    let mut colors = Colors::new();
    let first = colors.client.new_surface();
    let second = colors.client.new_surface();
    colors.client.make(colors.manager, GET_SURFACE, &[], &[first]);
    colors.client.make(colors.manager, GET_SURFACE, &[], &[second]);
    assert!(colors.client.protocol_error().is_none());
}

#[test]
fn an_icc_creator_is_an_unsupported_feature() {
    let mut colors = Colors::new();
    colors.client.make(colors.manager, CREATE_ICC_CREATOR, &[], &[]);
    assert_eq!(
        colors.client.protocol_error(),
        Some((colors.manager, UNSUPPORTED_FEATURE))
    );
}

#[test]
fn the_windows_scrgb_description_is_an_unsupported_feature() {
    let mut colors = Colors::new();
    colors.client.make(colors.manager, CREATE_WINDOWS_SCRGB, &[], &[]);
    assert_eq!(
        colors.client.protocol_error(),
        Some((colors.manager, UNSUPPORTED_FEATURE))
    );
}

#[test]
fn destroying_the_manager_keeps_what_it_made() {
    let mut colors = Colors::new();
    let description = colors.output_description();
    colors.client.send(colors.manager, MANAGER_DESTROY, &[]);
    colors.client.make(description, GET_INFORMATION, &[], &[]);
    assert!(colors.client.protocol_error().is_none());
}

#[test]
fn a_description_of_the_output_tells_everything_it_says_after_the_flush() {
    let mut colors = Colors::new();
    let description = colors.output_description();
    let info = colors.client.make(description, GET_INFORMATION, &[], &[]);
    assert!(colors.events(info).is_empty());

    colors.client.flush_color_information();
    assert_eq!(
        colors.events(info),
        vec![
            (
                PRIMARIES,
                vec![
                    640_000, 330_000, 300_000, 600_000, 150_000, 60_000, 312_700, 329_000
                ]
            ),
            (PRIMARIES_NAMED, vec![PRIMARIES_SRGB]),
            (TF_NAMED, vec![COMPOUND_POWER_24]),
            (LUMINANCES, vec![2000, 80, 80]),
            (INFO_DONE, vec![]),
        ]
    );
}

#[test]
fn a_client_of_version_one_gets_the_old_name_in_the_information() {
    let (mut colors, _) = Colors::at_version(1);
    let description = colors.output_description();
    let info = colors.client.make(description, GET_INFORMATION, &[], &[]);
    colors.client.flush_color_information();
    assert!(colors.events(info).contains(&(TF_NAMED, vec![SRGB_V1])));
}

#[test]
fn the_answers_that_wait_for_the_flush_have_a_cap_per_client() {
    let mut colors = Colors::new();
    let description = colors.output_description();
    for _ in 0..64 {
        colors.client.make(description, GET_INFORMATION, &[], &[]);
    }
    colors.client.messages();
    assert!(colors.client.protocol_error().is_none());

    colors.client.make(description, GET_INFORMATION, &[], &[]);
    assert_eq!(
        colors.client.protocol_error(),
        Some((description, NO_INFORMATION))
    );
}

#[test]
fn a_description_made_by_a_client_has_no_information_to_ask_for() {
    let mut colors = Colors::new();
    let creator = colors
        .client
        .make(colors.manager, CREATE_PARAMETRIC_CREATOR, &[], &[]);
    colors.client.send(creator, 1, &[GAMMA22]);
    colors.client.send(creator, 3, &[PRIMARIES_SRGB]);
    let description = colors.client.make(creator, 0, &[], &[]);
    colors.client.make(description, GET_INFORMATION, &[], &[]);
    assert_eq!(
        colors.client.protocol_error(),
        Some((description, NO_INFORMATION))
    );
}

#[test]
fn the_feedback_object_is_made_for_a_surface() {
    let mut colors = Colors::new();
    let surface = colors.client.new_surface();
    colors
        .client
        .make(colors.manager, GET_SURFACE_FEEDBACK, &[], &[surface]);
    assert!(colors.client.protocol_error().is_none());
}
