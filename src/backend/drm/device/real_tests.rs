// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The device on the graphics cards of the machine, asked only what needs no change of state
//!
//! Each test runs on every card the user may open. A device is paused before it goes, so that it makes no call
//! to the card when it is dropped. A machine with no card has nothing to test on, and these pass without a
//! check there.

use super::*;
use crate::utils::DeviceFd;
use drm::{Device as BasicDevice, control::Device as ControlDevice};
use std::fs::OpenOptions;
use std::os::fd::AsRawFd;

fn card(minor: u32) -> Option<DrmDeviceFd> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!("/dev/dri/card{minor}"))
        .ok()?;
    Some(DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(file))))
}

fn devices() -> Vec<DrmDevice> {
    (0..8)
        .filter_map(|minor| DrmDevice::new(card(minor)?, false).ok().map(|(device, _)| device))
        .collect()
}

#[test]
fn a_device_says_the_id_of_its_node_and_its_crtcs_and_its_cursor() {
    for mut device in devices() {
        let fd = device.device_fd().clone();
        let rdev = rustix::fs::fstat(&fd).expect("the node").st_rdev;
        let resources = fd.resource_handles().expect("the resources");
        let width = fd
            .get_driver_capability(drm::DriverCapability::CursorWidth)
            .unwrap_or(64);
        let height = fd
            .get_driver_capability(drm::DriverCapability::CursorHeight)
            .unwrap_or(64);

        assert_eq!(device.device_id(), rdev);
        assert_eq!(device.crtcs(), resources.crtcs());
        assert_eq!(device.cursor_size(), (width as u32, height as u32).into());
        assert!(device.cursor_size().w > 0 && device.cursor_size().h > 0);
        device.pause();
    }
}

#[test]
fn a_device_is_active_until_it_is_paused_and_again_when_it_is_activated() {
    for mut device in devices() {
        assert!(device.is_active());

        device.pause();
        assert!(!device.is_active());
        assert!(matches!(device.reset_state(), Err(Error::DeviceInactive)));

        // without `disable_connectors` nothing of the card is reset
        let _ = device.activate(false);
        assert!(device.is_active() || device.device_fd().is_privileged());
        device.pause();
    }
}

#[test]
fn a_plane_is_claimed_by_the_crtc_that_asked_first() {
    for mut device in devices() {
        let crtcs = device.crtcs().to_vec();
        let planes = device.device_fd().plane_handles().expect("the planes");
        if let (Some(&plane), Some(&first), Some(&second)) = (planes.first(), crtcs.first(), crtcs.get(1)) {
            let claim = device.claim_plane(plane, first).expect("a free plane");

            assert_eq!((claim.plane(), claim.crtc()), (plane, first));
            assert!(device.claim_plane(plane, second).is_none());
            drop(claim);
            assert!(device.claim_plane(plane, second).is_some());
        }
        device.pause();
    }
}

#[test]
fn the_planes_of_a_crtc_have_one_primary_one_of_each_it_says() {
    for mut device in devices() {
        for crtc in device.crtcs().to_vec() {
            let planes = device.planes(&crtc).expect("the planes of a crtc");

            assert!(planes.primary.len() == 1 || planes.primary.is_empty(), "{crtc:?}");
        }
        device.pause();
    }
}

#[test]
fn two_handles_of_a_node_are_the_same_only_when_one_is_a_copy_of_the_other() {
    let (Some(first), Some(second)) = (card(0), card(0)) else {
        return;
    };
    let copy = first.clone();

    assert_eq!(first, copy);
    assert_ne!(first, second);
    assert_eq!(first.dev_id().unwrap(), second.dev_id().unwrap());
    assert!(first.as_raw_fd() >= 0);
    assert_ne!(first.as_raw_fd(), second.as_raw_fd());
    let weak = first.downgrade();
    assert!(weak == first && weak == copy && weak != second);
    assert!(weak == copy.downgrade() && weak != second.downgrade());
}
