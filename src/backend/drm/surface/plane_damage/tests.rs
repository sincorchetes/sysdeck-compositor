// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The damage clips of a plane, made as a blob on the graphics cards of the machine
//!
//! A blob can be made by any client of a card, with no master. A machine with no card has nothing to test on,
//! and these pass without a check there.

use super::*;
use crate::utils::DeviceFd;
use drm::control::Device as ControlDevice;
use std::fs::OpenOptions;

fn cards() -> Vec<DrmDeviceFd> {
    (0..8)
        .filter_map(|minor| {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!("/dev/dri/card{minor}"))
                .ok()?;
            Some(DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(file))))
        })
        .collect()
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

fn source(x: f64, y: f64, w: f64, h: f64) -> Rectangle<f64, Buffer> {
    Rectangle::new((x, y).into(), (w, h).into())
}

/// The rectangles `(x1, y1, x2, y2)` that a blob holds
fn rectangles_of(device: &DrmDeviceFd, clips: &PlaneDamageClips) -> Vec<[i32; 4]> {
    let drm::control::property::Value::Blob(id) = clips.blob() else {
        panic!("the damage is a blob");
    };
    let data = device.get_property_blob(id).expect("the blob is on the card");
    data.as_chunks::<16>()
        .0
        .iter()
        .map(|chunk| {
            let number = |at: usize| i32::from_ne_bytes(chunk[at..at + 4].try_into().unwrap());
            [number(0), number(4), number(8), number(12)]
        })
        .collect()
}

fn clips(
    device: &DrmDeviceFd,
    src: Rectangle<f64, Buffer>,
    dst: Rectangle<i32, Physical>,
    damage: &[Rectangle<i32, Physical>],
) -> Option<PlaneDamageClips> {
    PlaneDamageClips::from_damage(
        device,
        src,
        dst,
        Transform::Normal,
        Transform::Normal,
        damage.iter().copied(),
    )
    .expect("the card makes the blob")
}

#[test]
fn no_damage_makes_no_clips() {
    for device in cards() {
        assert!(clips(&device, source(0.0, 0.0, 100.0, 100.0), rect(0, 0, 100, 100), &[]).is_none());
    }
}

#[test]
fn the_damage_of_a_plane_that_shows_its_buffer_whole_is_in_the_blob_as_it_is() {
    for device in cards() {
        let made = clips(
            &device,
            source(0.0, 0.0, 100.0, 100.0),
            rect(0, 0, 100, 100),
            &[rect(10, 20, 30, 40), rect(0, 0, 5, 5)],
        )
        .expect("clips");

        assert_eq!(rectangles_of(&device, &made), [[10, 20, 40, 60], [0, 0, 5, 5]]);
    }
}

#[test]
fn the_damage_goes_to_the_scale_of_the_buffer_against_the_plane_and_to_where_the_source_starts() {
    for device in cards() {
        let scaled = clips(
            &device,
            source(0.0, 0.0, 200.0, 200.0),
            rect(0, 0, 100, 100),
            &[rect(10, 20, 30, 40)],
        )
        .expect("clips");
        let shifted = clips(
            &device,
            source(5.0, 7.0, 100.0, 100.0),
            rect(0, 0, 100, 100),
            &[rect(10, 20, 30, 40)],
        )
        .expect("clips");

        assert_eq!(rectangles_of(&device, &scaled), [[20, 40, 80, 120]]);
        assert_eq!(rectangles_of(&device, &shifted), [[15, 27, 45, 67]]);
    }
}

#[test]
fn a_blob_is_kept_while_a_copy_of_the_clips_is_and_given_back_to_the_card_with_the_last() {
    for device in cards() {
        let made = clips(
            &device,
            source(0.0, 0.0, 10.0, 10.0),
            rect(0, 0, 10, 10),
            &[rect(1, 1, 2, 2)],
        )
        .expect("clips");
        let copy = made.clone();
        let drm::control::property::Value::Blob(id) = made.blob() else {
            panic!("the damage is a blob");
        };
        assert_ne!(id, 0);

        drop(made);
        assert!(device.get_property_blob(id).is_ok(), "a copy is alive");
        drop(copy);

        assert!(device.get_property_blob(id).is_err(), "the blob was destroyed");
    }
}
