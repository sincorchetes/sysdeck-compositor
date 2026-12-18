// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A compositor that offers a client the protocols under test and does nothing with what it asks

use std::sync::Arc;

use wayland_server::{
    Client, DisplayHandle,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::{wl_buffer::WlBuffer, wl_seat::WlSeat, wl_surface::WlSurface},
};

use super::{
    capture::Capture, input::Input, more::More, reads::read_committed_buffer, selection::Selection,
    shells::Shells, surfaces::Surfaces, tools::Tools,
};
use crate::{
    utils::Serial,
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorHandler, CompositorState},
        fractional_scale::{FractionalScaleHandler, FractionalScaleManagerState},
        shell::xdg::{PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState},
        shm::{ShmHandler, ShmState},
        single_pixel_buffer::SinglePixelBufferState,
        viewporter::ViewporterState,
    },
};
use wayland_protocols::xdg::shell::server::xdg_toplevel;

#[derive(Default)]
pub(super) struct FuzzClientData {
    compositor: CompositorClientState,
}

impl ClientData for FuzzClientData {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

pub(super) struct FuzzState {
    compositor: CompositorState,
    shm: ShmState,
    xdg_shell: XdgShellState,
    pub(super) input: Input,
    pub(super) more: More,
    pub(super) tools: Tools,
    pub(super) shells: Shells,
    pub(super) capture: Capture,
    pub(super) selection: Selection,
    pub(super) surfaces: Surfaces,
}

impl FuzzState {
    pub(super) fn new(display: &DisplayHandle) -> Self {
        // the globals that are only offered: they stay in the display after their states drop
        ViewporterState::new::<Self>(display);
        SinglePixelBufferState::new::<Self>(display);
        FractionalScaleManagerState::new::<Self>(display);
        let input = Input::new(display);
        let selection = Selection::new(display, &input.primary_selection);
        Self {
            compositor: CompositorState::new_v6::<Self>(display),
            shm: ShmState::new::<Self>(display, []),
            xdg_shell: XdgShellState::new::<Self>(display),
            input,
            more: More::new(display),
            tools: Tools::new(display),
            shells: Shells::new(display),
            capture: Capture::new(display),
            selection,
            surfaces: Surfaces::default(),
        }
    }

    pub(super) fn client_data() -> Arc<FuzzClientData> {
        Arc::new(FuzzClientData::default())
    }
}

impl CompositorHandler for FuzzState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<FuzzClientData>().unwrap().compositor
    }

    fn new_surface(&mut self, surface: &WlSurface) {
        self.surfaces.created.push(surface.clone());
    }

    fn new_subsurface(&mut self, surface: &WlSurface, parent: &WlSurface) {
        self.surfaces.subsurfaces.push((surface.clone(), parent.clone()));
    }

    fn commit(&mut self, surface: &WlSurface) {
        self.surfaces.committed.push(surface.clone());
        read_committed_buffer(surface);
    }

    fn destroyed(&mut self, _surface: &WlSurface) {
        self.surfaces.destroyed += 1;
    }
}

impl ShmHandler for FuzzState {
    fn shm_state(&self) -> &ShmState {
        &self.shm
    }
}

impl BufferHandler for FuzzState {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

impl FractionalScaleHandler for FuzzState {
    fn new_fractional_scale(&mut self, _surface: WlSurface) {}
}

impl XdgShellHandler for FuzzState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        // what a compositor does with a new window: gives it a size and the focus, and configures it
        surface.with_pending_state(|state| {
            state.size = Some((800, 600).into());
            state.bounds = Some((1920, 1080).into());
            state.states.set(xdg_toplevel::State::Activated);
        });
        surface.send_configure();
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {}

    fn grab(&mut self, _surface: PopupSurface, _seat: WlSeat, _serial: Serial) {}

    fn reposition_request(&mut self, _surface: PopupSurface, _positioner: PositionerState, _token: u32) {}
}

crate::delegate_dispatch2!(FuzzState);
