// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The seat, the outputs and the protocols of input and selection the fuzzer offers

use wayland_server::{DisplayHandle, protocol::wl_surface::WlSurface};

use super::state::FuzzState;
use crate::{
    input::{SeatHandler, SeatState, pointer::CursorImageStatus, tablet::TabletSeatHandler},
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    wayland::{
        cursor_shape::CursorShapeManagerState,
        output::{OutputHandler, OutputManagerState},
        pointer_constraints::PointerConstraintsState,
        relative_pointer::RelativePointerManagerState,
        selection::{
            data_device::{DataDeviceHandler, DataDeviceState},
            primary_selection::{PrimarySelectionHandler, PrimarySelectionState},
        },
        text_input::TextInputManagerState,
    },
};

/// What the compositor keeps for the seat, the outputs and the selection
pub(super) struct Input {
    pub(super) seat_state: SeatState<FuzzState>,
    pub(super) data_device: DataDeviceState,
    pub(super) primary_selection: PrimarySelectionState,
    /// The cursor images the clients asked for
    pub(super) cursor: Vec<CursorImageStatus>,
    /// The cursor images the tablet tools were given
    pub(super) tablet_cursor: Vec<CursorImageStatus>,
    /// What the compositor was told about the text inputs
    pub(super) text_calls: Vec<super::text_input::TextCall>,
    /// What the compositor was told about pointer constraints
    pub(super) constraints: Vec<super::constraints::ConstraintCall>,
    /// The LED states the keyboard reported, oldest first
    pub(super) leds: Vec<crate::input::keyboard::LedState>,
    /// The output the compositor offers, kept to change it and to ask what it knows
    pub(super) output: Output,
}

impl Input {
    pub(super) fn new(display: &DisplayHandle) -> Self {
        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat::<&str>(display, "seat0");
        seat.add_pointer();
        let _ = seat.add_keyboard(Default::default(), 200, 25);
        seat.add_touch();

        let output = Output::new(
            "fuzz-0".into(),
            PhysicalProperties {
                size: (200, 150).into(),
                subpixel: Subpixel::Unknown,
                make: "fuzz".into(),
                model: "fuzz".into(),
                serial_number: "0".into(),
            },
        );
        let mode = Mode {
            size: (1920, 1080).into(),
            refresh: 60000,
        };
        output.change_current_state(Some(mode), None, Some(Scale::Integer(1)), Some((0, 0).into()));
        output.create_global::<FuzzState>(display);

        // the globals that are only offered: they stay in the display after their states drop
        OutputManagerState::new_with_xdg_output::<FuzzState>(display);
        CursorShapeManagerState::new::<FuzzState>(display);
        PointerConstraintsState::new::<FuzzState>(display);
        RelativePointerManagerState::new::<FuzzState>(display);
        TextInputManagerState::new::<FuzzState>(display);

        Self {
            seat_state,
            data_device: DataDeviceState::new::<FuzzState>(display),
            primary_selection: PrimarySelectionState::new::<FuzzState>(display),
            cursor: Vec::new(),
            tablet_cursor: Vec::new(),
            text_calls: Vec::new(),
            constraints: Vec::new(),
            leds: Vec::new(),
            output,
        }
    }
}

impl SeatHandler for FuzzState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn cursor_image(&mut self, _seat: &crate::input::Seat<Self>, image: CursorImageStatus) {
        self.input.cursor.push(image);
    }

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.input.seat_state
    }

    fn led_state_changed(
        &mut self,
        _seat: &crate::input::Seat<Self>,
        led_state: crate::input::keyboard::LedState,
    ) {
        self.input.leds.push(led_state);
    }
}

impl TabletSeatHandler for FuzzState {
    type ToolFocus = WlSurface;

    fn tablet_tool_image(
        &mut self,
        _tool: &crate::backend::input::TabletToolDescriptor,
        image: CursorImageStatus,
    ) {
        self.input.tablet_cursor.push(image);
    }
}

impl OutputHandler for FuzzState {}

impl DataDeviceHandler for FuzzState {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.input.data_device
    }
}

impl PrimarySelectionHandler for FuzzState {
    fn primary_selection_state(&mut self) -> &mut PrimarySelectionState {
        &mut self.input.primary_selection
    }
}
