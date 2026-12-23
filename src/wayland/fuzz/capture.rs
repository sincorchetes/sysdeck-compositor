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
    utils::{Buffer as BufferCoords, Rectangle, Size, Transform},
    wayland::{
        color_management::{ColorManagementHandler, ColorManagementState, ImageDescription, Supported},
        foreign_toplevel_list::ForeignToplevelHandle,
        image_capture_source::{
            ImageCaptureSource, ImageCaptureSourceHandler, OutputCaptureSourceHandler,
            OutputCaptureSourceState, ToplevelCaptureSourceHandler, ToplevelCaptureSourceState,
        },
        image_copy_capture::{
            BufferConstraints, CursorSession, CursorSessionRef, Frame, FrameRef, ImageCopyCaptureHandler,
            ImageCopyCaptureState, Session, SessionRef,
        },
    },
};
use wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_frame_v1::FailureReason;

/// What the compositor keeps for these protocols
pub(super) struct Capture {
    pub(super) color: ColorManagementState,
    output_sources: OutputCaptureSourceState,
    toplevel_sources: ToplevelCaptureSourceState,
    copy: ImageCopyCaptureState,
    /// The sessions the clients opened, kept the way a compositor that updates them would
    pub(super) sessions: Vec<Session>,
    pub(super) cursor_sessions: Vec<CursorSession>,
    /// The frames asked for, answered one by one as the next ones come
    frames: usize,
    /// What the compositor answers to a frame
    pub(super) result: CaptureResult,
    /// What each frame it was given had: the id of its buffer and the damage the client marked
    pub(crate) seen: Vec<SeenFrame>,
    /// The frames the compositor keeps without answering, when it is told to
    pub(super) held: Vec<Frame>,
    /// Whether the compositor refuses every source it is asked to capture
    pub(super) refuse: bool,
    /// How many frames, sessions and cursor sessions the clients destroyed
    pub(super) destroyed: Destroyed,
    /// The sources the clients made, and what they stand for
    pub(super) made: Vec<(ImageCaptureSource, SourceMade)>,
    /// The ids of the sources the compositor was told were destroyed
    pub(super) sources_gone: Vec<usize>,
    /// Whether the output and the surfaces are described as HDR10, not as sRGB
    pub(super) hdr: bool,
}

/// What a capture source made by a client stands for
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceMade {
    /// An output, by its name
    Output(String),
    /// A toplevel, by its identifier
    Toplevel(String),
}

/// What the compositor was told was destroyed
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Destroyed {
    pub(crate) frames: usize,
    pub(crate) sessions: usize,
    pub(crate) cursor_sessions: usize,
}

/// What the compositor of the fuzzer does with a frame it is asked to capture
#[derive(Clone, Debug)]
pub(crate) enum CaptureResult {
    /// One in two succeeds and the others fail, as a compositor that cannot always capture
    Alternate,
    /// A success with what the test says
    Succeed {
        transform: Transform,
        damage: Option<Vec<Rectangle<i32, BufferCoords>>>,
        presented: Duration,
    },
    /// A failure with that reason
    Fail(FailureReason),
    /// The frame is dropped, which fails it
    Drop,
    /// The frame is kept and not answered
    Hold,
}

/// A frame the compositor was asked to capture
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SeenFrame {
    /// The protocol id of the buffer attached
    pub(crate) buffer: u32,
    pub(crate) damage: Vec<Rectangle<i32, BufferCoords>>,
    /// The place, in the order the compositor was given them, of the session the frame belongs to
    pub(crate) session: Option<usize>,
}

impl Capture {
    fn described(&self) -> ImageDescription {
        if self.hdr {
            ImageDescription::hdr10()
        } else {
            ImageDescription::srgb()
        }
    }

    pub(super) fn new(display: &DisplayHandle) -> Self {
        Self {
            color: ColorManagementState::new::<FuzzState>(display, Supported::default()),
            output_sources: OutputCaptureSourceState::new::<FuzzState>(display),
            toplevel_sources: ToplevelCaptureSourceState::new::<FuzzState>(display),
            copy: ImageCopyCaptureState::new::<FuzzState>(display),
            sessions: Vec::new(),
            cursor_sessions: Vec::new(),
            frames: 0,
            result: CaptureResult::Alternate,
            seen: Vec::new(),
            held: Vec::new(),
            refuse: false,
            destroyed: Destroyed::default(),
            made: Vec::new(),
            sources_gone: Vec::new(),
            hdr: false,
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
        self.capture.described()
    }

    fn preferred_image_description(&mut self, _surface: &WlSurface) -> ImageDescription {
        self.capture.described()
    }
}

impl ImageCaptureSourceHandler for FuzzState {
    fn source_destroyed(&mut self, source: ImageCaptureSource) {
        self.capture.sources_gone.push(source.id());
    }
}

impl OutputCaptureSourceHandler for FuzzState {
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
        &mut self.capture.output_sources
    }

    fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
        self.capture
            .made
            .push((source, SourceMade::Output(output.name())));
    }
}

impl ToplevelCaptureSourceHandler for FuzzState {
    fn toplevel_capture_source_state(&mut self) -> &mut ToplevelCaptureSourceState {
        &mut self.capture.toplevel_sources
    }

    fn toplevel_source_created(&mut self, source: ImageCaptureSource, toplevel: ForeignToplevelHandle) {
        self.capture
            .made
            .push((source, SourceMade::Toplevel(toplevel.identifier())));
    }
}

impl ImageCopyCaptureHandler for FuzzState {
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState {
        &mut self.capture.copy
    }

    fn capture_constraints(&mut self, _source: &ImageCaptureSource) -> Option<BufferConstraints> {
        (!self.capture.refuse).then(constraints)
    }

    fn cursor_capture_constraints(
        &mut self,
        _source: &ImageCaptureSource,
        _pointer: &WlPointer,
    ) -> Option<BufferConstraints> {
        (!self.capture.refuse).then(constraints)
    }

    fn new_session(&mut self, session: Session) {
        self.capture.sessions.push(session);
    }

    fn new_cursor_session(&mut self, session: CursorSession) {
        self.capture.cursor_sessions.push(session);
    }

    fn cursor_frame(&mut self, _session: &CursorSessionRef, frame: Frame) {
        // what the default does (fail it), unless the test wants to look at the frame
        if matches!(self.capture.result, CaptureResult::Hold) {
            self.capture.held.push(frame);
        } else {
            frame.fail(FailureReason::Unknown);
        }
    }

    fn frame_aborted(&mut self, _frame: FrameRef) {
        self.capture.destroyed.frames += 1;
    }

    fn session_destroyed(&mut self, _session: SessionRef) {
        self.capture.destroyed.sessions += 1;
    }

    fn cursor_session_destroyed(&mut self, _session: CursorSessionRef) {
        self.capture.destroyed.cursor_sessions += 1;
    }

    fn frame(&mut self, session: &SessionRef, frame: Frame) {
        let session = self.capture.sessions.iter().position(|owned| owned == session);
        self.capture.seen.push(SeenFrame {
            session,
            buffer: wayland_server::Resource::id(&frame.buffer()).protocol_id(),
            damage: frame.damage(),
        });
        match self.capture.result.clone() {
            CaptureResult::Alternate => {
                self.capture.frames += 1;
                if self.capture.frames.is_multiple_of(2) {
                    frame.success(Transform::Normal, None, Duration::from_millis(1));
                } else {
                    frame.fail(FailureReason::Unknown);
                }
            }
            CaptureResult::Succeed {
                transform,
                damage,
                presented,
            } => frame.success(transform, damage, presented),
            CaptureResult::Fail(reason) => frame.fail(reason),
            CaptureResult::Drop => drop(frame),
            CaptureResult::Hold => self.capture.held.push(frame),
        }
    }
}
