// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use crate::{
    backend::{
        allocator::{Format, Fourcc, Modifier},
        renderer::{Color32F, utils::Buffer as WaylandBuffer},
    },
    utils::{Buffer as BufferCoords, DeviceFd, Size},
    wayland::fuzz::client::FuzzClient,
};
use drm::control::framebuffer;
use std::cell::Cell;
use wayland_server::protocol::wl_buffer::WlBuffer;

struct Plain;

impl Buffer for Plain {
    fn size(&self) -> Size<i32, BufferCoords> {
        (1, 1).into()
    }

    fn format(&self) -> Format {
        Format {
            code: Fourcc::Argb8888,
            modifier: Modifier::Linear,
        }
    }
}

#[derive(Debug)]
struct Fb(framebuffer::Handle);

impl AsRef<framebuffer::Handle> for Fb {
    fn as_ref(&self) -> &framebuffer::Handle {
        &self.0
    }
}

impl Framebuffer for Fb {
    fn format(&self) -> Format {
        Format {
            code: Fourcc::Argb8888,
            modifier: Modifier::Linear,
        }
    }
}

/// An exporter that says yes or no to every buffer and remembers how it was asked
struct Exporter {
    accepts: bool,
    opaque_asked: Cell<Option<bool>>,
}

impl Exporter {
    fn new(accepts: bool) -> Self {
        Self {
            accepts,
            opaque_asked: Cell::new(None),
        }
    }
}

impl ExportFramebuffer<Plain> for Exporter {
    type Framebuffer = Fb;
    type Error = std::io::Error;

    fn add_framebuffer(
        &self,
        _drm: &DrmDeviceFd,
        _buffer: ExportBuffer<'_, Plain>,
        use_opaque: bool,
    ) -> Result<Option<Fb>, std::io::Error> {
        self.opaque_asked.set(Some(use_opaque));
        Ok(self
            .accepts
            .then(|| Fb(drm::control::from_u32(5).expect("not zero"))))
    }

    fn can_add_framebuffer(&self, _buffer: &ExportBuffer<'_, Plain>) -> bool {
        self.accepts
    }
}

/// A device fd of nothing: no call is made on it
fn nowhere() -> DrmDeviceFd {
    let file = std::fs::File::open("/dev/null").expect("/dev/null");
    DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(file)))
}

#[test]
fn a_wayland_buffer_is_exported_and_a_solid_color_is_not() {
    let mut client = FuzzClient::new();
    let id = client.shm_buffer(8, 8);
    client.messages();
    let wayland = WaylandBuffer::with_implicit(client.resource::<WlBuffer>(id));
    let storage = UnderlyingStorage::Wayland(&wayland);
    let solid = UnderlyingStorage::SolidColor(Color32F::new(0.0, 0.0, 0.0, 1.0));

    assert!(matches!(
        ExportBuffer::<Plain>::from_underlying_storage(&storage),
        Some(ExportBuffer::Wayland(_))
    ));
    assert!(ExportBuffer::<Plain>::from_underlying_storage(&solid).is_none());
}

fn through<E: ExportFramebuffer<Plain, Framebuffer = Fb, Error = std::io::Error>>(
    exporter: &E,
    opaque: bool,
) -> (bool, Option<Fb>) {
    let can = exporter.can_add_framebuffer(&ExportBuffer::Allocator(&Plain));
    let fb = exporter
        .add_framebuffer(&nowhere(), ExportBuffer::Allocator(&Plain), opaque)
        .expect("no error");
    (can, fb)
}

#[test]
fn an_exporter_behind_a_mutex_answers_what_the_one_inside_does() {
    for accepts in [true, false] {
        let inner = Arc::new(Mutex::new(Exporter::new(accepts)));

        let (can, fb) = through(&inner, true);

        assert_eq!(can, accepts);
        assert_eq!(fb.is_some(), accepts);
        assert_eq!(inner.lock().unwrap().opaque_asked.get(), Some(true));
    }
}

#[test]
fn an_exporter_behind_a_refcell_answers_what_the_one_inside_does() {
    for accepts in [true, false] {
        let inner = Rc::new(RefCell::new(Exporter::new(accepts)));

        let (can, fb) = through(&inner, false);

        assert_eq!(can, accepts);
        assert_eq!(
            fb.map(|fb| *fb.as_ref()),
            accepts.then(|| drm::control::from_u32(5).unwrap())
        );
        assert_eq!(inner.borrow().opaque_asked.get(), Some(false));
    }
}
