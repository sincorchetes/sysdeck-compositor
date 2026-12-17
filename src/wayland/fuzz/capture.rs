// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The protocols to capture the screen and to describe color

use std::time::Duration;

use wayland_server::{
    DisplayHandle,
    protocol::{wl_pointer::WlPointer, wl_shm::Format, wl_surface::WlSurface},
};

use super::state::FuzzState;
use crate::{
    output::Output,
    utils::{Size, Transform},
    wayland::{
        color_management::{ColorManagementHandler, ColorManagementState, ImageDescription, Supported},
        foreign_toplevel_list::ForeignToplevelHandle,
        image_capture_source::{
            ImageCaptureSource, ImageCaptureSourceHandler, OutputCaptureSourceHandler,
            OutputCaptureSourceState, ToplevelCaptureSourceHandler, ToplevelCaptureSourceState,
        },
        image_copy_capture::{
            BufferConstraints, CursorSession, Frame, ImageCopyCaptureHandler, ImageCopyCaptureState, Session,
            SessionRef,
        },
    },
};
use wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_frame_v1::FailureReason;

/// What the compositor keeps for these protocols
pub(super) struct Capture {
    color: ColorManagementState,
    output_sources: OutputCaptureSourceState,
    toplevel_sources: ToplevelCaptureSourceState,
    copy: ImageCopyCaptureState,
    /// The sessions the clients opened, kept the way a compositor that updates them would
    sessions: Vec<Session>,
    cursor_sessions: Vec<CursorSession>,
    /// The frames asked for, answered one by one as the next ones come
    frames: usize,
}

impl Capture {
    pub(super) fn new(display: &DisplayHandle) -> Self {
        Self {
            color: ColorManagementState::new::<FuzzState>(display, Supported::default()),
            output_sources: OutputCaptureSourceState::new::<FuzzState>(display),
            toplevel_sources: ToplevelCaptureSourceState::new::<FuzzState>(display),
            copy: ImageCopyCaptureState::new::<FuzzState>(display),
            sessions: Vec::new(),
            cursor_sessions: Vec::new(),
            frames: 0,
        }
    }
}

fn constraints() -> BufferConstraints {
    BufferConstraints {
        size: Size::from((64, 64)),
        shm: vec![Format::Argb8888],
        dma: None,
    }
}

impl ColorManagementHandler for FuzzState {
    fn color_management_state(&mut self) -> &mut ColorManagementState {
        &mut self.capture.color
    }

    fn output_image_description(&mut self, _output: &Output) -> ImageDescription {
        ImageDescription::srgb()
    }

    fn preferred_image_description(&mut self, _surface: &WlSurface) -> ImageDescription {
        ImageDescription::srgb()
    }
}

impl ImageCaptureSourceHandler for FuzzState {}

impl OutputCaptureSourceHandler for FuzzState {
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
        &mut self.capture.output_sources
    }
}

impl ToplevelCaptureSourceHandler for FuzzState {
    fn toplevel_capture_source_state(&mut self) -> &mut ToplevelCaptureSourceState {
        &mut self.capture.toplevel_sources
    }

    fn toplevel_source_created(&mut self, _source: ImageCaptureSource, _toplevel: ForeignToplevelHandle) {}
}

impl ImageCopyCaptureHandler for FuzzState {
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState {
        &mut self.capture.copy
    }

    fn capture_constraints(&mut self, _source: &ImageCaptureSource) -> Option<BufferConstraints> {
        Some(constraints())
    }

    fn cursor_capture_constraints(
        &mut self,
        _source: &ImageCaptureSource,
        _pointer: &WlPointer,
    ) -> Option<BufferConstraints> {
        Some(constraints())
    }

    fn new_session(&mut self, session: Session) {
        self.capture.sessions.push(session);
    }

    fn new_cursor_session(&mut self, session: CursorSession) {
        self.capture.cursor_sessions.push(session);
    }

    fn frame(&mut self, _session: &SessionRef, frame: Frame) {
        // one in two frames is a success, the others a failure, as a compositor that cannot always capture
        self.capture.frames += 1;
        if self.capture.frames % 2 == 0 {
            frame.success(Transform::Normal, None, Duration::from_millis(1));
        } else {
            frame.fail(FailureReason::Unknown);
        }
    }
}
