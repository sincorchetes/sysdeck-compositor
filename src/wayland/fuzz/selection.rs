// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The clipboard, the primary selection and the data control protocols, and what the compositor sees of them

use std::{fs::File, io::Write, os::fd::OwnedFd};

use wayland_server::{DisplayHandle, protocol::wl_surface::WlSurface};

use super::state::FuzzState;
use crate::{
    input::{
        Seat,
        dnd::{DnDGrab, DndGrabHandler, DndTarget, GrabType, Source},
        pointer::Focus,
    },
    utils::{Logical, Point, Serial},
    wayland::selection::{
        SelectionHandler, SelectionSource, SelectionTarget, data_device::WaylandDndGrabHandler,
        ext_data_control, wlr_data_control,
    },
};

/// What the compositor says to the data a compositor-side selection is asked for
pub(crate) const COMPOSITOR_DATA: &[u8] = b"from the compositor";

/// What a client did to the selection that the compositor is told about
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Call {
    /// A client set (or cleared) the selection of a kind, with these mime types
    New {
        ty: SelectionTarget,
        mime_types: Option<Vec<String>>,
    },
    /// A client asked for the data of a selection the compositor set, in this mime type
    Send { ty: SelectionTarget, mime_type: String },
    /// The user let go of a drag; `validated` says whether the target accepted what was offered
    Dropped { validated: bool },
    /// A drag ended without a drop
    DragCancelled,
}

/// What the compositor keeps for the data control protocols and the calls it got
pub(super) struct Selection {
    display: DisplayHandle,
    pub(super) wlr: wlr_data_control::DataControlState,
    pub(super) ext: ext_data_control::DataControlState,
    pub(super) calls: Vec<Call>,
    /// What a drop was made on, printed, oldest first
    pub(super) drop_targets: Vec<Option<String>>,
}

impl Selection {
    pub(super) fn new(
        display: &DisplayHandle,
        primary: &crate::wayland::selection::primary_selection::PrimarySelectionState,
    ) -> Self {
        Self {
            display: display.clone(),
            wlr: wlr_data_control::DataControlState::new::<FuzzState, _>(display, Some(primary), |_| true),
            ext: ext_data_control::DataControlState::new::<FuzzState, _>(display, Some(primary), |_| true),
            calls: Vec::new(),
            drop_targets: Vec::new(),
        }
    }
}

impl SelectionHandler for FuzzState {
    type SelectionUserData = ();

    fn new_selection(&mut self, ty: SelectionTarget, source: Option<SelectionSource>, _seat: Seat<Self>) {
        let mime_types = source.map(|source| source.mime_types());
        self.selection.calls.push(Call::New { ty, mime_types });
    }

    fn send_selection(
        &mut self,
        ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        _seat: Seat<Self>,
        _user_data: &(),
    ) {
        let _ = File::from(fd).write_all(COMPOSITOR_DATA);
        self.selection.calls.push(Call::Send { ty, mime_type });
    }
}

impl WaylandDndGrabHandler for FuzzState {
    /// A compositor that starts the drag the client asks for, from the grab of the pointer
    fn dnd_requested<S: Source>(
        &mut self,
        source: S,
        _icon: Option<WlSurface>,
        seat: Seat<Self>,
        serial: Serial,
        type_: GrabType,
    ) {
        match type_ {
            GrabType::Pointer => {
                let start = seat.get_pointer().and_then(|pointer| {
                    let start = pointer.grab_start_data()?;
                    Some((pointer, start))
                });
                match start {
                    Some((pointer, start)) => {
                        let grab = DnDGrab::new_pointer(&self.selection.display, start, source, seat);
                        pointer.set_grab(self, grab, serial, Focus::Clear);
                    }
                    None => source.cancel(),
                }
            }
            GrabType::Touch => {
                let start = seat.get_touch().and_then(|touch| {
                    let start = touch.grab_start_data()?;
                    Some((touch, start))
                });
                match start {
                    Some((touch, start)) => {
                        let grab = DnDGrab::new_touch(&self.selection.display, start, source, seat);
                        touch.set_grab(self, grab, serial);
                    }
                    None => source.cancel(),
                }
            }
        }
    }
}

impl DndGrabHandler for FuzzState {
    fn dropped(
        &mut self,
        target: Option<DndTarget<'_, Self>>,
        validated: bool,
        _seat: Seat<Self>,
        _location: Point<f64, Logical>,
    ) {
        self.selection
            .drop_targets
            .push(target.map(|target| format!("{target:?}")));
        self.selection.calls.push(Call::Dropped { validated });
    }

    fn cancelled(&mut self, _seat: Seat<Self>, _location: Point<f64, Logical>) {
        self.selection.calls.push(Call::DragCancelled);
    }
}

impl wlr_data_control::DataControlHandler for FuzzState {
    fn data_control_state(&mut self) -> &mut wlr_data_control::DataControlState {
        &mut self.selection.wlr
    }
}

impl ext_data_control::DataControlHandler for FuzzState {
    fn data_control_state(&mut self) -> &mut ext_data_control::DataControlState {
        &mut self.selection.ext
    }
}
