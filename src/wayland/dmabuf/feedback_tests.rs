// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the builder of the dmabuf feedback, of its equality and of what it sends

use super::*;
use crate::wayland::buffer::raw_client::{Message, RawClient, RawState};

pub(super) const MAIN: libc::dev_t = 7;
pub(super) const OTHER: libc::dev_t = 9;

pub(super) fn format(code: Fourcc) -> Format {
    Format {
        code,
        modifier: Modifier::Linear,
    }
}

pub(super) fn argb() -> Format {
    format(Fourcc::Argb8888)
}

pub(super) fn xrgb() -> Format {
    format(Fourcc::Xrgb8888)
}

pub(super) fn abgr() -> Format {
    format(Fourcc::Abgr8888)
}

pub(super) fn xbgr() -> Format {
    format(Fourcc::Xbgr8888)
}

pub(super) fn no_flags() -> TrancheFlags {
    TrancheFlags::empty()
}

pub(super) fn indices_of(feedback: &DmabufFeedback) -> Vec<Vec<usize>> {
    feedback
        .0
        .tranches
        .iter()
        .map(|tranche| tranche.indices.iter().copied().collect())
        .collect()
}

pub(super) fn new_feedback_resource(
    client: &RawClient,
    version: u32,
    surface: Option<&WlSurface>,
) -> zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1 {
    let data = DmabufFeedbackData {
        known_default_feedbacks: Arc::default(),
        surface: surface.map(Resource::downgrade),
    };
    client
        .client
        .create_resource::<_, _, RawState>(&client.handle(), version, data)
        .unwrap()
}

/// The opcodes of the events written to the client, in order
pub(super) fn opcodes(client: &mut RawClient) -> Vec<u16> {
    client
        .messages()
        .into_iter()
        .map(|message| match message {
            Message::Event { opcode, .. } => opcode,
            Message::ProtocolError { .. } => panic!("the client got an error"),
        })
        .collect()
}

#[test]
fn the_main_tranche_comes_after_the_preference_tranches_without_their_formats() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb(), xrgb()])
        .add_preference_tranche(MAIN, TrancheFlags::Sampling, [argb()], 3..=6)
        .build()
        .unwrap();

    assert_eq!(indices_of(&feedback), vec![vec![0], vec![1]]);
}

#[test]
fn a_preference_tranche_for_another_device_does_not_take_formats_from_the_main_tranche() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb(), xrgb()])
        .add_preference_tranche(OTHER, TrancheFlags::Sampling, [argb()], 3..=6)
        .add_preference_tranche(MAIN, no_flags(), [xrgb()], 3..=6)
        .build()
        .unwrap();

    assert_eq!(indices_of(&feedback), vec![vec![0], vec![1], vec![0, 1]]);
}

#[test]
fn a_main_tranche_that_is_fully_covered_is_left_out() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb()])
        .add_preference_tranche(MAIN, TrancheFlags::Sampling, [argb()], 3..=6)
        .build()
        .unwrap();

    assert_eq!(indices_of(&feedback), vec![vec![0]]);
}

#[test]
fn a_format_is_not_repeated_in_two_tranches_with_the_same_device_and_flags() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [])
        .add_preference_tranche(MAIN, no_flags(), [argb(), xrgb()], 3..=6)
        .add_preference_tranche(MAIN, no_flags(), [xrgb(), abgr()], 3..=6)
        .build()
        .unwrap();

    assert_eq!(indices_of(&feedback), vec![vec![0, 1], vec![2]]);
}

#[test]
fn a_format_may_be_in_tranches_that_differ_in_device_or_in_flags() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [])
        .add_preference_tranche(MAIN, no_flags(), [argb()], 3..=6)
        .add_preference_tranche(OTHER, no_flags(), [argb()], 3..=6)
        .add_preference_tranche(MAIN, TrancheFlags::Scanout, [argb()], 3..=6)
        .build()
        .unwrap();

    assert_eq!(indices_of(&feedback), vec![vec![0], vec![0], vec![0]]);
}

#[test]
fn a_tranche_whose_formats_were_all_given_before_is_skipped() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [])
        .add_preference_tranche(MAIN, no_flags(), [argb()], 3..=6)
        .add_preference_tranche(MAIN, no_flags(), [argb()], 3..=6)
        .add_preference_tranche(MAIN, no_flags(), [], 3..=6)
        .build()
        .unwrap();

    assert_eq!(indices_of(&feedback), vec![vec![0]]);
}

#[test]
fn the_format_table_has_sixteen_bytes_per_format() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb(), xrgb(), abgr()])
        .build()
        .unwrap();

    assert_eq!(feedback.0.format_table.file.size(), 3 * 16);
}

#[test]
fn a_format_is_written_as_its_code_a_zero_and_its_modifier() {
    let entry = DmabufFeedbackFormat {
        format: 0x0102_0304,
        _reserved: 0,
        modifier: 0x1112_1314_1516_1718,
    };
    let mut expected = Vec::new();
    expected.extend_from_slice(&0x0102_0304u32.to_ne_bytes());
    expected.extend_from_slice(&[0; 4]);
    expected.extend_from_slice(&0x1112_1314_1516_1718u64.to_ne_bytes());

    assert_eq!(entry.to_ne_bytes().to_vec(), expected);
}

#[test]
fn feedbacks_built_the_same_way_are_equal_and_a_clone_is_too() {
    let build = || {
        DmabufFeedbackBuilder::new(MAIN, [argb(), xrgb()])
            .add_preference_tranche(OTHER, TrancheFlags::Scanout, [xrgb()], 4..=6)
            .build()
            .unwrap()
    };
    let feedback = build();

    assert_eq!(feedback, build());
    assert_eq!(feedback, feedback.clone());
}

#[test]
fn feedbacks_that_differ_in_device_formats_or_tranches_are_not_equal() {
    let base = DmabufFeedbackBuilder::new(MAIN, [argb()]).build().unwrap();
    let other_device = DmabufFeedbackBuilder::new(OTHER, [argb()]).build().unwrap();
    let other_formats = DmabufFeedbackBuilder::new(MAIN, [xrgb()]).build().unwrap();
    let other_tranches = DmabufFeedbackBuilder::new(MAIN, [argb()])
        .add_preference_tranche(MAIN, TrancheFlags::Scanout, [argb()], 3..=6)
        .build()
        .unwrap();

    assert_ne!(base, other_device);
    assert_ne!(base, other_formats);
    assert_ne!(base, other_tranches);
}

#[test]
fn the_main_formats_are_those_of_the_sampling_tranches_of_the_main_device_seen_by_version_3() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb()])
        .add_preference_tranche(OTHER, TrancheFlags::Sampling, [xrgb()], 3..=6)
        .add_preference_tranche(MAIN, no_flags(), [abgr()], 3..=6)
        .add_preference_tranche(MAIN, TrancheFlags::Sampling, [xbgr()], 4..=6)
        .build()
        .unwrap();

    assert_eq!(feedback.main_formats(), vec![argb()]);
}

#[test]
fn the_main_formats_of_several_sampling_tranches_are_joined_in_order() {
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb()])
        .add_preference_tranche(MAIN, TrancheFlags::Sampling, [xrgb()], 3..=6)
        .build()
        .unwrap();

    assert_eq!(feedback.main_formats(), vec![xrgb(), argb()]);
}
