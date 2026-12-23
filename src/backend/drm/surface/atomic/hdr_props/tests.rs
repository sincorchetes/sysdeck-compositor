// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{collections::HashMap, num::NonZeroU32};

use super::*;
use crate::backend::drm::hdr::HdrOutput;

const METADATA_PROP: u32 = 70;
const COLORSPACE_PROP: u32 = 71;

fn conn(n: u32) -> connector::Handle {
    NonZeroU32::new(n).unwrap().into()
}

fn prop(n: u32) -> property::Handle {
    NonZeroU32::new(n).unwrap().into()
}

fn mapping(props: &[(u32, &[(&str, u32)])]) -> PropMapping {
    let mut mapping = PropMapping::default();
    for (connector, names) in props {
        let props: HashMap<String, property::Handle> = names
            .iter()
            .map(|(name, handle)| (name.to_string(), prop(*handle)))
            .collect();
        mapping.connectors.insert(conn(*connector), props);
    }
    mapping
}

fn full() -> PropMapping {
    mapping(&[(
        1,
        &[
            (METADATA, METADATA_PROP),
            (COLORSPACE, COLORSPACE_PROP),
            ("CRTC_ID", 5),
        ],
    )])
}

#[test]
fn hdr_sets_the_metadata_blob_and_the_colorspace_of_the_connector() {
    let blob = property::Value::Blob(33);
    let [metadata, colorspace] = hdr_properties(&full(), conn(1), blob, 9).unwrap();
    assert_eq!(metadata.0, prop(METADATA_PROP));
    assert!(matches!(metadata.1, property::Value::Blob(33)));
    assert_eq!(colorspace.0, prop(COLORSPACE_PROP));
    assert!(matches!(colorspace.1, property::Value::UnsignedRange(9)));
}

#[test]
fn hdr_needs_both_properties_and_says_which_one_is_missing() {
    let blob = property::Value::Blob(33);
    let no_colorspace = mapping(&[(1, &[(METADATA, METADATA_PROP)])]);
    let err = hdr_properties(&no_colorspace, conn(1), blob, 9).unwrap_err();
    assert!(
        matches!(err, Error::UnknownProperty { name: COLORSPACE, .. }),
        "{err:?}"
    );

    let no_metadata = mapping(&[(1, &[(COLORSPACE, COLORSPACE_PROP)])]);
    let err = hdr_properties(&no_metadata, conn(1), blob, 9).unwrap_err();
    assert!(
        matches!(err, Error::UnknownProperty { name: METADATA, .. }),
        "{err:?}"
    );
}

#[test]
fn hdr_on_a_connector_that_is_not_known_is_an_error() {
    let err = hdr_properties(&full(), conn(2), property::Value::Blob(1), 0).unwrap_err();
    assert!(
        matches!(err, Error::UnknownConnector(handle) if handle == conn(2)),
        "{err:?}"
    );
}

#[test]
fn going_back_to_sdr_clears_the_metadata_and_picks_the_default_colorspace() {
    let [metadata, colorspace] = <[_; 2]>::try_from(default_properties(&full(), conn(1), Some(0))).unwrap();
    assert_eq!(metadata.0, prop(METADATA_PROP));
    assert!(matches!(metadata.1, property::Value::Blob(0)));
    assert_eq!(colorspace.0, prop(COLORSPACE_PROP));
    assert!(matches!(colorspace.1, property::Value::UnsignedRange(0)));
}

#[test]
fn going_back_to_sdr_leaves_the_colorspace_alone_if_its_default_is_not_known() {
    let props = default_properties(&full(), conn(1), None);
    assert_eq!(props.len(), 1);
    assert_eq!(props[0].0, prop(METADATA_PROP));
}

#[test]
fn going_back_to_sdr_leaves_out_what_the_connector_does_not_have() {
    let only_colorspace = mapping(&[(1, &[(COLORSPACE, COLORSPACE_PROP)])]);
    let props = default_properties(&only_colorspace, conn(1), Some(0));
    assert_eq!(props.len(), 1);
    assert_eq!(props[0].0, prop(COLORSPACE_PROP));

    let none = mapping(&[(1, &[("CRTC_ID", 5)])]);
    assert!(default_properties(&none, conn(1), Some(0)).is_empty());
    assert!(default_properties(&full(), conn(9), Some(0)).is_empty());
}

fn colorspaces() -> Vec<(u64, &'static CStr)> {
    vec![
        (0, c"Default"),
        (2, c"BT2020_YCC"),
        (9, c"BT2020_RGB"),
        (10, c"BT2020_RGBX"),
    ]
}

#[test]
fn a_colorspace_is_found_by_its_name_whatever_its_number() {
    let find = |mode| find_value(colorspaces().into_iter(), mode);
    assert_eq!(find(ColorspaceMode::Default), Some(0));
    assert_eq!(find(ColorspaceMode::Bt2020Rgb), Some(9));
}

#[test]
fn a_colorspace_that_the_connector_does_not_offer_is_not_found() {
    let only_default = colorspaces().into_iter().take(1);
    assert_eq!(find_value(only_default, ColorspaceMode::Bt2020Rgb), None);
    assert_eq!(find_value(std::iter::empty(), ColorspaceMode::Default), None);
}

fn state(hdr: Option<HdrOutput>) -> State {
    State {
        active: true,
        mode: Mode::from(drm_ffi::drm_mode_modeinfo::default()),
        blob: property::Value::Unknown(0),
        vrr: false,
        hdr,
        max_bpc: None,
        connectors: [conn(1)].into_iter().collect(),
    }
}

#[test]
fn a_state_that_differs_only_in_its_hdr_output_is_a_state_that_needs_a_commit() {
    let hdr = HdrOutput::hdr10(1000.0, 0.005);
    assert_eq!(state(None), state(None));
    assert_eq!(state(Some(hdr)), state(Some(hdr)));
    assert_ne!(state(None), state(Some(hdr)));
    assert_ne!(state(Some(hdr)), state(Some(HdrOutput::hdr10(600.0, 0.005))));
}

#[test]
fn clearing_a_state_takes_the_hdr_output_away() {
    let mut cleared = state(Some(HdrOutput::hdr10(1000.0, 0.005)));
    cleared.clear();
    assert_eq!(cleared.hdr, None);
}
