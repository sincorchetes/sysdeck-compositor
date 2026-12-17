// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of what a dmabuf feedback sends to a client

use super::feedback_tests::*;
use super::*;
use crate::wayland::buffer::raw_client::{Message, RawClient};

const DONE: u16 = 0;
const FORMAT_TABLE: u16 = 1;
const MAIN_DEVICE: u16 = 2;
const TRANCHE_DONE: u16 = 3;
const TRANCHE_TARGET_DEVICE: u16 = 4;
const TRANCHE_FORMATS: u16 = 5;
const TRANCHE_FLAGS: u16 = 6;

fn args_of(client: &mut RawClient, wanted: u16) -> Vec<Vec<u8>> {
    client
        .messages()
        .into_iter()
        .filter_map(|message| match message {
            Message::Event { opcode, args, .. } if opcode == wanted => Some(args),
            _ => None,
        })
        .collect()
}

#[test]
fn version_5_gets_the_main_device_and_no_sampling_flag() {
    let mut client = RawClient::new();
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb()]).build().unwrap();
    let resource = new_feedback_resource(&client, 5, None);

    feedback.send(&resource);

    assert_eq!(
        opcodes(&mut client),
        [
            MAIN_DEVICE,
            FORMAT_TABLE,
            TRANCHE_TARGET_DEVICE,
            TRANCHE_FLAGS,
            TRANCHE_FORMATS,
            TRANCHE_DONE,
            DONE
        ]
    );
    feedback.send(&resource);
    let flags = args_of(&mut client, TRANCHE_FLAGS);
    assert_eq!(flags, vec![0u32.to_ne_bytes().to_vec()]);
}

#[test]
fn version_6_has_no_main_device_and_keeps_the_sampling_flag() {
    let mut client = RawClient::new();
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb()]).build().unwrap();
    let resource = new_feedback_resource(&client, 6, None);

    feedback.send(&resource);

    let flags = args_of(&mut client, TRANCHE_FLAGS);
    assert_eq!(flags, vec![TrancheFlags::Sampling.bits().to_ne_bytes().to_vec()]);
    feedback.send(&resource);
    assert_eq!(
        opcodes(&mut client),
        [
            FORMAT_TABLE,
            TRANCHE_TARGET_DEVICE,
            TRANCHE_FLAGS,
            TRANCHE_FORMATS,
            TRANCHE_DONE,
            DONE
        ]
    );
}

#[test]
fn only_the_tranches_for_the_version_of_the_client_are_sent() {
    let mut client = RawClient::new();
    let feedback = DmabufFeedbackBuilder::new(MAIN, [argb()])
        .add_preference_tranche(OTHER, TrancheFlags::Scanout, [xrgb()], 6..=6)
        .build()
        .unwrap();

    feedback.send(&new_feedback_resource(&client, 5, None));
    let version_5 = opcodes(&mut client)
        .iter()
        .filter(|op| **op == TRANCHE_DONE)
        .count();
    feedback.send(&new_feedback_resource(&client, 6, None));
    let version_6 = opcodes(&mut client)
        .iter()
        .filter(|op| **op == TRANCHE_DONE)
        .count();

    assert_eq!((version_5, version_6), (1, 2));
}
