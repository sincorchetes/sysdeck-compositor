// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A real DRM render node for the tests, and the timeline a client would make on it
//!
//! A syncobj lives in the kernel, so these tests need a render node that the user running them can open.
//! Where there is none, a test prints that it was skipped and returns.

use std::{fs::OpenOptions, os::fd::OwnedFd};

use drm::control::{Device as ControlDevice, syncobj::Handle};

use crate::{backend::drm::DrmDeviceFd, utils::DeviceFd};

/// The first render node of the machine that can make a syncobj, opened for reading and writing
pub(super) fn render_node() -> Option<DrmDeviceFd> {
    let mut paths: Vec<_> = std::fs::read_dir("/dev/dri")
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("renderD"))
        })
        .collect();
    paths.sort();
    paths.into_iter().find_map(|path| {
        let file = OpenOptions::new().read(true).write(true).open(path).ok()?;
        let device = DrmDeviceFd::new(DeviceFd::from(OwnedFd::from(file)));
        let handle = device.create_syncobj(false).ok()?;
        let _ = device.destroy_syncobj(handle);
        Some(device)
    })
}

/// Opens the render node for the test, or skips the test where there is none
macro_rules! gpu {
    () => {
        match crate::wayland::drm_syncobj::test_device::render_node() {
            Some(device) => device,
            None => {
                // A skipped test has to say so, and `tracing` has no subscriber in the tests: it would be silent.
                #[allow(clippy::disallowed_macros)]
                {
                    eprintln!("skipped: no DRM render node that can make a syncobj");
                }
                return;
            }
        }
    };
}
pub(super) use gpu;

/// A timeline as the client that made it holds it: on a device of its own, apart from the compositor's
pub(super) struct ClientTimeline {
    device: DrmDeviceFd,
    handle: Handle,
}

impl ClientTimeline {
    pub(super) fn new() -> Self {
        let device = render_node().expect("a test that makes a timeline opened the render node first");
        let handle = device.create_syncobj(false).unwrap();
        Self { device, handle }
    }

    /// The file descriptor that goes to the compositor
    pub(super) fn fd(&self) -> OwnedFd {
        self.device.syncobj_to_fd(self.handle, false).unwrap()
    }

    pub(super) fn signal(&self, point: u64) {
        self.device
            .syncobj_timeline_signal(&[self.handle], &[point])
            .unwrap();
    }

    /// The last point that was signaled
    pub(super) fn signaled(&self) -> u64 {
        let mut points = [0];
        self.device
            .syncobj_timeline_query(&[self.handle], &mut points, false)
            .unwrap();
        points[0]
    }
}
