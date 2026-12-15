// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A compositor with nothing in it but a client and the means to make surfaces for that client
//!
//! The surfaces are made from the server side (`Client::create_resource`), the way the code under
//! test would have made them when a request arrived, so a test can put a surface in any state a client
//! could bring it to and then call the function that handles it.

use std::{
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
};

use wayland_server::{
    Client, Display, DisplayHandle,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::wl_surface::WlSurface,
};

use crate::{
    input::{SeatHandler, SeatState, tablet::TabletSeatHandler},
    utils::Serial,
    wayland::{
        compositor::{
            self, CompositorClientState, CompositorHandler, CompositorState, SurfaceUserData,
            tree_init_for_tests,
        },
        output::{OutputHandler, OutputUserData},
        pointer_constraints::PointerConstraintsHandler,
        shell::xdg::{
            PopupState, PopupSurface, PositionerState, ToplevelSurface, XDG_POPUP_ROLE, XDG_TOPLEVEL_ROLE,
            XdgPopupSurfaceData, XdgPopupSurfaceRoleAttributes, XdgShellHandler, XdgShellState,
            XdgToplevelSurfaceRoleAttributes,
        },
    },
};

#[derive(Default)]
struct TestClientData {
    compositor: CompositorClientState,
}

impl ClientData for TestClientData {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// The state of the test compositor
pub(crate) struct TestState {
    compositor: CompositorState,
    xdg_shell: XdgShellState,
    pub(crate) seat_state: SeatState<TestState>,
}

impl CompositorHandler for TestState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<TestClientData>().unwrap().compositor
    }

    fn commit(&mut self, _surface: &WlSurface) {}
}

impl XdgShellHandler for TestState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell
    }

    fn new_toplevel(&mut self, _surface: ToplevelSurface) {}

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {}

    fn grab(
        &mut self,
        _surface: PopupSurface,
        _seat: wayland_server::protocol::wl_seat::WlSeat,
        _serial: Serial,
    ) {
    }

    fn reposition_request(&mut self, _surface: PopupSurface, _positioner: PositionerState, _token: u32) {}
}

impl SeatHandler for TestState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }
}

impl PointerConstraintsHandler for TestState {}

impl OutputHandler for TestState {}

impl TabletSeatHandler for TestState {
    type ToolFocus = WlSurface;
}

crate::delegate_dispatch2!(TestState);

/// Runs `f` on another thread and gives up on it after a few seconds
///
/// A call that never returns has to fail the test, not hang the whole run.
pub(crate) fn within_a_few_seconds<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(f());
    });
    receiver.recv_timeout(std::time::Duration::from_secs(5)).ok()
}

/// A display, its state, a connected client, and the peer end of the connection (kept so the client stays)
pub(crate) struct TestServer {
    pub(crate) display: Display<TestState>,
    #[allow(dead_code)]
    pub(crate) state: TestState,
    pub(crate) client: Client,
    _peer: UnixStream,
}

impl TestServer {
    pub(crate) fn new() -> Self {
        let display = Display::<TestState>::new().unwrap();
        let mut dh = display.handle();
        let state = TestState {
            compositor: CompositorState::new::<TestState>(&dh),
            xdg_shell: XdgShellState::new::<TestState>(&dh),
            seat_state: SeatState::new(),
        };
        let (server_end, peer) = UnixStream::pair().unwrap();
        let client = dh
            .insert_client(server_end, Arc::new(TestClientData::default()))
            .unwrap();
        Self {
            display,
            state,
            client,
            _peer: peer,
        }
    }

    pub(crate) fn handle(&self) -> DisplayHandle {
        self.display.handle()
    }

    /// A surface with no role, as `wl_compositor.create_surface` leaves it
    pub(crate) fn surface(&self) -> WlSurface {
        let surface = self
            .client
            .create_resource::<WlSurface, SurfaceUserData, TestState>(
                &self.handle(),
                6,
                SurfaceUserData::new::<TestState>(),
            )
            .unwrap();
        tree_init_for_tests(&surface);
        surface
    }

    /// A `wl_output` of this client standing for `output`
    pub(crate) fn wl_output(
        &self,
        output: &crate::output::Output,
    ) -> wayland_server::protocol::wl_output::WlOutput {
        self.client
            .create_resource::<wayland_server::protocol::wl_output::WlOutput, OutputUserData, TestState>(
                &self.handle(),
                4,
                OutputUserData::for_tests(output),
            )
            .unwrap()
    }

    /// A surface the way `xdg_surface.get_toplevel` leaves it
    pub(crate) fn toplevel(&self) -> WlSurface {
        let surface = self.surface();
        compositor::give_role(&surface, XDG_TOPLEVEL_ROLE).unwrap();
        compositor::with_states(&surface, |states| {
            states
                .data_map
                .insert_if_missing_threadsafe(|| Mutex::new(XdgToplevelSurfaceRoleAttributes::default()));
        });
        surface
    }

    /// A surface the way `xdg_surface.get_popup` leaves it, with the given parent
    pub(crate) fn popup(&self, parent: Option<&WlSurface>) -> WlSurface {
        let surface = self.surface();
        compositor::give_role(&surface, XDG_POPUP_ROLE).unwrap();
        compositor::with_states(&surface, |states| {
            states.data_map.insert_if_missing_threadsafe(|| {
                let mut attributes = XdgPopupSurfaceRoleAttributes::default();
                attributes.parent = parent.cloned();
                attributes.server_pending = Some(PopupState::default());
                Mutex::new(attributes)
            });
        });
        surface
    }

    /// Change the parent a popup has, as `xdg_popup` of another protocol (layer shell) can
    pub(crate) fn set_popup_parent(&self, popup: &WlSurface, parent: Option<&WlSurface>) {
        compositor::with_states(popup, |states| {
            states
                .data_map
                .get::<XdgPopupSurfaceData>()
                .unwrap()
                .lock()
                .unwrap()
                .parent = parent.cloned();
        });
    }
}
