// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Lookup of the gpus of a seat and their driver.

use super::*;

/// Returns the path of the primary GPU device if any
///
/// Might be used for filtering of [`UdevEvent::Added`] or for manual
/// [`DrmDevice`](crate::backend::drm::DrmDevice) initialization.
pub fn primary_gpu<S: AsRef<str>>(seat: S) -> io::Result<Option<PathBuf>> {
    let gpu_devices = gpus_for_seat(seat)?;

    fn has_boot_vga(device: &Device) -> bool {
        if let Ok(Some(pci)) = device.parent_with_subsystem(Path::new("pci")) {
            if let Some(id) = pci.attribute_value("boot_vga") {
                return id == "1";
            }
        }
        false
    }

    // 1st priority: GPU with boot_vga=1
    if let Some(path) = gpu_devices
        .iter()
        .filter(|device| has_boot_vga(device))
        .flat_map(|device| device.devnode().map(PathBuf::from))
        .next()
    {
        return Ok(Some(path));
    }

    let gpu_paths = {
        let mut gpu_paths = gpu_devices
            .into_iter()
            .flat_map(|device| device.devnode().map(PathBuf::from))
            .collect::<Vec<_>>();
        gpu_paths.sort();
        gpu_paths
    };

    // 2nd priority: GPU with a render node
    #[cfg(feature = "backend_drm")]
    if let Some(path) = gpu_paths.iter().find(|path| {
        DrmNode::from_path(path)
            .ok()
            .and_then(|node| node.node_with_type(NodeType::Render))
            .is_some_and(|res| res.is_ok())
    }) {
        return Ok(Some(path.clone()));
    }

    // 3rd priority: first GPU in alphabetical order
    Ok(gpu_paths.first().cloned())
}

/// Returns the paths of all available GPU devices
///
/// Might be used for manual  [`DrmDevice`](crate::backend::drm::DrmDevice)
/// initialization.
pub fn all_gpus<S: AsRef<str>>(seat: S) -> io::Result<Vec<PathBuf>> {
    let mut gpus = gpus_for_seat(seat)?
        .into_iter()
        .flat_map(|device| device.devnode().map(PathBuf::from))
        .collect::<Vec<_>>();
    gpus.sort();
    Ok(gpus)
}

fn gpus_for_seat<S: AsRef<str>>(seat: S) -> io::Result<Vec<Device>> {
    let mut enumerator = Enumerator::new()?;
    enumerator.match_subsystem("drm")?;
    enumerator.match_sysname("card[0-9]*")?;
    let gpus = enumerator
        .scan_devices()?
        .filter(|device| is_on_seat(device.property_value("ID_SEAT"), seat.as_ref()))
        .collect::<Vec<_>>();
    Ok(gpus)
}

/// Whether a device with this `ID_SEAT` property is on `seat`; a device with none is on `seat0`
pub(super) fn is_on_seat(id_seat: Option<&std::ffi::OsStr>, seat: &str) -> bool {
    id_seat
        .map(|x| x.to_os_string())
        .unwrap_or_else(|| OsString::from("seat0"))
        == *seat
}

/// Whether a device name is that of a card (`card0`), as `card[0-9]*` says: not a render node
pub(super) fn is_card_node(sysname: &std::ffi::OsStr) -> bool {
    sysname
        .to_str()
        .and_then(|name| name.strip_prefix("card"))
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// Returns the loaded driver for a device named by it's [`dev_t`].
pub fn driver(dev: dev_t) -> io::Result<Option<OsString>> {
    let mut enumerator = Enumerator::new()?;
    enumerator.match_subsystem("drm")?;
    enumerator.match_sysname("card[0-9]*")?;
    Ok(enumerator
        .scan_devices()?
        .filter(|device| device.devnum() == Some(dev))
        .flat_map(|dev| {
            let mut device = Some(dev);
            while let Some(dev) = device {
                if dev.driver().is_some() {
                    return dev.driver().map(std::ffi::OsStr::to_os_string);
                }
                device = dev.parent();
            }
            None
        })
        .next())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::{is_card_node, is_on_seat};

    #[test]
    fn a_card_is_told_from_a_render_node_and_from_a_connector() {
        assert!(is_card_node(OsStr::new("card0")));
        assert!(is_card_node(OsStr::new("card12")));
        assert!(!is_card_node(OsStr::new("renderD128")));
        assert!(!is_card_node(OsStr::new("card")));
        assert!(!is_card_node(OsStr::new("cardx")));
    }

    #[test]
    fn a_device_without_a_seat_is_on_seat0() {
        assert!(is_on_seat(None, "seat0"));
        assert!(!is_on_seat(None, "seat1"));
        assert!(is_on_seat(Some(OsStr::new("seat1")), "seat1"));
        assert!(!is_on_seat(Some(OsStr::new("seat1")), "seat0"));
    }
}
