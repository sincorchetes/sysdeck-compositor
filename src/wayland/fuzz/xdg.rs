// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The xdg shell of the compositor of the fuzzer: it configures what is new and records what the clients ask

use wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use wayland_protocols::xdg::shell::server::xdg_toplevel;
use wayland_server::{
    DisplayHandle,
    protocol::{wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface},
};

use super::state::FuzzState;
use crate::{
    utils::{Logical, Point, Serial},
    wayland::shell::xdg::{
        Configure, PopupSurface, PositionerState, ShellClient, ToplevelSurface, XdgShellHandler,
        XdgShellState,
        dialog::{ToplevelDialogHint, XdgDialogHandler, XdgDialogState},
    },
};

/// What the clients asked of the xdg shell, and what it told the compositor
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum XdgCall {
    NewClient,
    ClientPong,
    ClientDestroyed,
    NewToplevel,
    NewPopup,
    Move {
        serial: u32,
    },
    Resize {
        serial: u32,
        edges: xdg_toplevel::ResizeEdge,
    },
    ShowWindowMenu {
        serial: u32,
        x: i32,
        y: i32,
    },
    Maximize,
    Unmaximize,
    Fullscreen {
        output: bool,
    },
    Unfullscreen,
    Minimize,
    AckConfigure {
        serial: u32,
    },
    Grab {
        serial: u32,
    },
    Reposition {
        token: u32,
    },
    ToplevelDestroyed,
    PopupDestroyed,
    AppId,
    Title,
    ParentChanged,
    NewDecoration,
    RequestMode(Mode),
    UnsetMode,
    DecorationDestroyed,
    DialogHint(ToplevelDialogHint),
}

/// The calls the compositor of the fuzzer got from the xdg shell
pub(super) struct Xdg {
    pub(super) calls: Vec<XdgCall>,
    // the global stays in the display while the state lives
    _dialog: XdgDialogState,
}

impl Xdg {
    pub(super) fn new(display: &DisplayHandle) -> Self {
        Self {
            calls: Vec::new(),
            _dialog: XdgDialogState::new::<FuzzState>(display),
        }
    }
}

impl XdgDialogHandler for FuzzState {
    fn dialog_hint_changed(&mut self, _toplevel: ToplevelSurface, hint: ToplevelDialogHint) {
        self.xdg.calls.push(XdgCall::DialogHint(hint));
    }
}

impl XdgShellHandler for FuzzState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell
    }

    fn new_client(&mut self, _client: ShellClient) {
        self.xdg.calls.push(XdgCall::NewClient);
    }

    fn client_pong(&mut self, _client: ShellClient) {
        self.xdg.calls.push(XdgCall::ClientPong);
    }

    fn client_destroyed(&mut self, _client: ShellClient) {
        self.xdg.calls.push(XdgCall::ClientDestroyed);
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::NewToplevel);
        // what a compositor does with a new window: gives it a size and the focus, and configures it
        surface.with_pending_state(|state| {
            state.size = Some((800, 600).into());
            state.bounds = Some((1920, 1080).into());
            state.states.set(xdg_toplevel::State::Activated);
        });
        surface.send_configure();
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {
        self.xdg.calls.push(XdgCall::NewPopup);
    }

    fn move_request(&mut self, _surface: ToplevelSurface, _seat: WlSeat, serial: Serial) {
        self.xdg.calls.push(XdgCall::Move {
            serial: serial.into(),
        });
    }

    fn resize_request(
        &mut self,
        _surface: ToplevelSurface,
        _seat: WlSeat,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        self.xdg.calls.push(XdgCall::Resize {
            serial: serial.into(),
            edges,
        });
    }

    fn show_window_menu(
        &mut self,
        _surface: ToplevelSurface,
        _seat: WlSeat,
        serial: Serial,
        location: Point<i32, Logical>,
    ) {
        self.xdg.calls.push(XdgCall::ShowWindowMenu {
            serial: serial.into(),
            x: location.x,
            y: location.y,
        });
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::Maximize);
        surface.send_configure();
    }

    fn unmaximize_request(&mut self, _surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::Unmaximize);
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, output: Option<WlOutput>) {
        self.xdg.calls.push(XdgCall::Fullscreen {
            output: output.is_some(),
        });
        surface.send_configure();
    }

    fn unfullscreen_request(&mut self, _surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::Unfullscreen);
    }

    fn minimize_request(&mut self, _surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::Minimize);
    }

    fn ack_configure(&mut self, _surface: WlSurface, configure: Configure) {
        let serial = match configure {
            Configure::Toplevel(configure) => configure.serial,
            Configure::Popup(configure) => configure.serial,
        };
        self.xdg.calls.push(XdgCall::AckConfigure {
            serial: serial.into(),
        });
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: WlSeat, serial: Serial) {
        self.xdg.calls.push(XdgCall::Grab {
            serial: serial.into(),
        });
    }

    fn reposition_request(&mut self, _surface: PopupSurface, _positioner: PositionerState, token: u32) {
        self.xdg.calls.push(XdgCall::Reposition { token });
    }

    fn toplevel_destroyed(&mut self, _surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::ToplevelDestroyed);
    }

    fn popup_destroyed(&mut self, _surface: PopupSurface) {
        self.xdg.calls.push(XdgCall::PopupDestroyed);
    }

    fn app_id_changed(&mut self, _surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::AppId);
    }

    fn title_changed(&mut self, _surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::Title);
    }

    fn parent_changed(&mut self, _surface: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::ParentChanged);
    }
}
