// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The lists of formats of the outputs: how they are chosen and kept, and how a manager keeps them
//!
//! The manager is made on the graphics cards of the machine, and asked only what needs no change of state: no
//! output is created. A machine with no card has nothing to test the manager on, and those pass without a check.

use std::{fs::OpenOptions, num::NonZeroU32};

use super::*;
use crate::{
    backend::{
        allocator::gbm::{GbmAllocator, GbmBufferFlags},
        drm::{
            DrmDeviceFd,
            exporter::gbm::{GbmFramebufferExporter, NodeFilter},
        },
    },
    utils::DeviceFd,
};

fn crtc(n: u32) -> crtc::Handle {
    NonZeroU32::new(n).unwrap().into()
}

const EIGHT: DrmFourcc = DrmFourcc::Xrgb8888;
const TEN: DrmFourcc = DrmFourcc::Xrgb2101010;

#[test]
fn an_output_has_the_list_of_the_manager_until_it_is_given_one_of_its_own() {
    let mut own = OutputFormats::new();
    own.insert(crtc(2), vec![TEN, EIGHT]);
    let manager = [EIGHT];

    assert_eq!(formats_for(&own, &manager, crtc(1)), [EIGHT]);
    assert_eq!(formats_for(&own, &manager, crtc(2)), [TEN, EIGHT]);
}

#[test]
fn a_list_is_kept_for_a_crtc_and_the_one_it_had_is_given_back() {
    let mut own = OutputFormats::new();

    assert_eq!(keep(&mut own, crtc(1), vec![TEN]), Ok(None));
    assert_eq!(keep(&mut own, crtc(1), vec![EIGHT]), Ok(Some(vec![TEN])));
    assert_eq!(own[&crtc(1)], [EIGHT]);
    assert_eq!(own.len(), 1);
}

#[test]
fn an_empty_list_is_refused_and_leaves_what_the_crtc_had() {
    let mut own = OutputFormats::new();
    keep(&mut own, crtc(1), vec![TEN]).unwrap();

    assert_eq!(keep(&mut own, crtc(1), vec![]), Err(EmptyOutputFormats));
    assert_eq!(own[&crtc(1)], [TEN]);
    assert_eq!(keep(&mut own, crtc(2), vec![]), Err(EmptyOutputFormats));
    assert!(!own.contains_key(&crtc(2)));
}

#[test]
fn what_a_crtc_had_before_is_put_back_and_no_list_is_put_back_as_none() {
    let mut own = OutputFormats::new();
    let before = keep(&mut own, crtc(1), vec![TEN]).unwrap();
    put_back(&mut own, crtc(1), before);
    assert!(!own.contains_key(&crtc(1)), "it had none");

    keep(&mut own, crtc(1), vec![EIGHT]).unwrap();
    let before = keep(&mut own, crtc(1), vec![TEN]).unwrap();
    put_back(&mut own, crtc(1), before);

    assert_eq!(own[&crtc(1)], [EIGHT]);
    assert_eq!(own.len(), 1);
}

type Manager =
    DrmOutputManager<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

fn managers() -> Vec<Manager> {
    (0..8)
        .filter_map(|minor| {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!("/dev/dri/card{minor}"))
                .ok()?;
            let fd = DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(file)));
            let (device, _) = DrmDevice::new(fd.clone(), false).ok()?;
            let gbm = crate::backend::allocator::gbm::GbmDevice::new(fd).ok()?;
            Some(DrmOutputManager::new(
                device,
                GbmAllocator::new(gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT),
                GbmFramebufferExporter::new(gbm.clone(), NodeFilter::None),
                Some(gbm),
                [EIGHT],
                [],
            ))
        })
        .collect()
}

#[test]
fn a_manager_keeps_the_list_of_an_output_while_it_is_locked_and_after() {
    for mut manager in managers() {
        {
            let mut locked = manager.lock();
            assert_eq!(locked.output_formats(crtc(1)), [EIGHT]);

            assert_eq!(locked.set_output_formats(crtc(1), vec![TEN, EIGHT]), Ok(None));
            assert_eq!(locked.output_formats(crtc(1)), [TEN, EIGHT]);
            assert_eq!(
                locked.output_formats(crtc(2)),
                [EIGHT],
                "the others keep the one of the manager"
            );
        }

        let mut locked = manager.lock();
        assert_eq!(
            locked.output_formats(crtc(1)),
            [TEN, EIGHT],
            "it survives the lock"
        );
        assert_eq!(
            locked.set_output_formats(crtc(1), vec![]),
            Err(EmptyOutputFormats)
        );
        assert_eq!(locked.clear_output_formats(crtc(1)), Some(vec![TEN, EIGHT]));
        assert_eq!(locked.clear_output_formats(crtc(1)), None);
        assert_eq!(locked.output_formats(crtc(1)), [EIGHT]);
        drop(locked);
        manager.pause();
    }
}

#[test]
fn a_manager_shows_the_lists_of_its_outputs_when_it_is_debugged() {
    for mut manager in managers() {
        manager.lock().set_output_formats(crtc(1), vec![TEN]).unwrap();

        assert!(format!("{manager:?}").contains("output_formats: {crtc::Handle(1): [DrmFourcc(XR30)]}"));
        let locked = manager.lock();
        let shown = format!("{locked:?}");
        assert!(
            shown.contains("output_formats: {crtc::Handle(1): [DrmFourcc(XR30)]}"),
            "{shown}"
        );
        drop(locked);
        manager.pause();
    }
}
