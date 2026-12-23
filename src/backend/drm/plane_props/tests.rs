// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The properties of the planes of the graphics cards of the machine, read as any client can read them
//!
//! Each test runs on every card the user may open, and asks only what needs no master. A machine with no
//! card has nothing to test on, and these pass without a check there.

use super::*;
use crate::utils::DeviceFd;
use drm::{ClientCapability, Device as BasicDevice, control::Device as ControlDevice};
use std::fs::OpenOptions;

fn cards() -> Vec<DrmDeviceFd> {
    (0..8)
        .filter_map(|minor| {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!("/dev/dri/card{minor}"))
                .ok()?;
            let device = DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(file)));
            device
                .set_client_capability(ClientCapability::UniversalPlanes, true)
                .ok()?;
            Some(device)
        })
        .collect()
}

/// The properties of a plane by name, with the value the kernel gave them
fn properties_of(device: &DrmDeviceFd, plane: plane::Handle) -> Vec<(String, u64)> {
    let set = device.get_properties(plane).expect("the properties of a plane");
    let (ids, values) = set.as_props_and_values();
    ids.iter()
        .zip(values)
        .map(|(&id, &value)| {
            let name = device
                .get_property(id)
                .expect("a property")
                .name()
                .to_string_lossy()
                .into_owned();
            (name, value)
        })
        .collect()
}

fn planes(device: &DrmDeviceFd) -> Vec<plane::Handle> {
    device.plane_handles().expect("the planes of the card")
}

#[test]
fn the_zpos_of_a_plane_is_the_value_of_its_property_or_none() {
    for device in cards() {
        for plane in planes(&device) {
            let properties = properties_of(&device, plane);
            let expected = properties
                .iter()
                .find(|(name, _)| name == "zpos")
                .map(|(_, value)| *value as i32);

            assert_eq!(
                plane_zpos(&device, plane).expect("the zpos"),
                expected,
                "{plane:?}"
            );
        }
    }
}

#[test]
fn a_plane_has_the_properties_it_has_and_not_the_others() {
    for device in cards() {
        for plane in planes(&device) {
            let names: Vec<_> = properties_of(&device, plane)
                .into_iter()
                .map(|(name, _)| name)
                .collect();

            for name in &names {
                assert!(plane_has_property(&device, plane, name).unwrap(), "{name}");
            }
            assert!(plane_has_property(&device, plane, "type").unwrap());
            assert!(!plane_has_property(&device, plane, "no such property").unwrap());
            assert!(!plane_has_property(&device, plane, "").unwrap());
        }
    }
}

#[test]
fn the_formats_of_a_plane_are_those_of_the_card_and_never_none() {
    for device in cards() {
        for plane in planes(&device) {
            let formats = plane_formats(&device, plane).expect("the formats");
            let info = device.get_plane(plane).expect("the plane");

            assert!(!formats.indexset().is_empty(), "{plane:?}");
            for code in info
                .formats()
                .iter()
                .flat_map(|raw| DrmFourcc::try_from(*raw).ok())
            {
                assert!(
                    formats.indexset().iter().any(|format| format.code == code),
                    "{plane:?} lost {code:?}"
                );
            }
            let has_in_formats = properties_of(&device, plane)
                .iter()
                .any(|(name, _)| name == "IN_FORMATS");
            let modifiers = formats
                .indexset()
                .iter()
                .any(|format| format.modifier != DrmModifier::Invalid);
            if !has_in_formats && plane_type(&device, plane).unwrap() != PlaneType::Cursor {
                assert!(!modifiers, "a plane without IN_FORMATS says no modifier");
            }
        }
    }
}

#[test]
fn the_size_hints_of_a_plane_are_there_only_when_its_blob_is() {
    for device in cards() {
        for plane in planes(&device) {
            let hints = properties_of(&device, plane)
                .into_iter()
                .find(|(name, _)| name == "SIZE_HINTS")
                .map(|(_, blob)| blob);

            let found = plane_size_hints(&device, plane).expect("the size hints");

            match hints {
                Some(blob) if blob != 0 => {
                    let found = found.expect("a blob gives hints");
                    assert!(!found.is_empty(), "{plane:?}");
                    assert!(found.iter().all(|size| size.w > 0 && size.h > 0));
                }
                _ => assert!(found.is_none(), "{plane:?}"),
            }
        }
    }
}

#[test]
fn the_type_of_a_plane_is_the_one_its_property_has() {
    for device in cards() {
        for plane in planes(&device) {
            let raw = properties_of(&device, plane)
                .into_iter()
                .find(|(name, _)| name == "type")
                .map(|(_, value)| value)
                .expect("a plane has a type");
            let expected = match raw {
                0 => PlaneType::Overlay,
                1 => PlaneType::Primary,
                2 => PlaneType::Cursor,
                other => panic!("a type the kernel does not have: {other}"),
            };

            assert_eq!(
                plane_type(&device, plane).expect("the type"),
                expected,
                "{plane:?}"
            );
        }
    }
}
