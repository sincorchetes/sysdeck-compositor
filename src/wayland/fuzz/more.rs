// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The rest of the protocols that take a request from a client and keep state for it

use super::state::FuzzState;
use super::xdg::XdgCall;
use crate::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use wayland_server::{DisplayHandle, Resource, protocol::wl_surface::WlSurface};

use crate::wayland::{
    alpha_modifier::AlphaModifierState,
    commit_timing::CommitTimingManagerState,
    content_type::ContentTypeState,
    fifo::FifoManagerState,
    foreign_toplevel_list::{ForeignToplevelListHandler, ForeignToplevelListState},
    idle_inhibit::{IdleInhibitHandler, IdleInhibitManagerState},
    keyboard_shortcuts_inhibit::{KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState},
    pointer_gestures::PointerGesturesState,
    presentation::PresentationState,
    shell::xdg::{
        ToplevelSurface,
        decoration::{XdgDecorationHandler, XdgDecorationState},
    },
    tablet_manager::TabletManagerState,
    xdg_activation::{XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData},
    xdg_foreign::{XdgForeignHandler, XdgForeignState},
    xdg_system_bell::{XdgSystemBellHandler, XdgSystemBellState},
};

/// The states the compositor keeps for these protocols
pub(super) struct More {
    pub(super) activation: XdgActivationState,
    pub(super) foreign: XdgForeignState,
    pub(super) keyboard_shortcuts_inhibit: KeyboardShortcutsInhibitState,
    pub(super) toplevel_list: ForeignToplevelListState,
    /// What the clients did with activation tokens
    pub(super) activation_calls: Vec<super::more_api::ActivationCall>,
    /// Whether the compositor refuses the tokens clients make
    pub(super) reject_tokens: bool,
    /// What the clients did with idle inhibitors
    pub(super) idle_calls: Vec<IdleCall>,
    /// The surface (protocol id) of every ring of the system bell
    pub(super) bell_calls: Vec<Option<u32>>,
}

/// A call of the compositor for an idle inhibitor, with the protocol id of the surface
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdleCall {
    Inhibit(u32),
    Uninhibit(u32),
}

impl More {
    pub(super) fn new(display: &DisplayHandle) -> Self {
        // the globals that are only offered: they stay in the display after their states drop
        AlphaModifierState::new::<FuzzState>(display);
        CommitTimingManagerState::new::<FuzzState>(display);
        ContentTypeState::new::<FuzzState>(display);
        FifoManagerState::new::<FuzzState>(display);
        IdleInhibitManagerState::new::<FuzzState>(display);
        PointerGesturesState::new::<FuzzState>(display);
        PresentationState::new::<FuzzState>(display, 1);
        TabletManagerState::new::<FuzzState>(display);
        XdgSystemBellState::new::<FuzzState>(display);
        XdgDecorationState::new::<FuzzState>(display);
        Self {
            activation: XdgActivationState::new::<FuzzState>(display),
            foreign: XdgForeignState::new::<FuzzState>(display),
            keyboard_shortcuts_inhibit: KeyboardShortcutsInhibitState::new::<FuzzState>(display),
            toplevel_list: ForeignToplevelListState::new::<FuzzState>(display),
            activation_calls: Vec::new(),
            reject_tokens: false,
            idle_calls: Vec::new(),
            bell_calls: Vec::new(),
        }
    }
}

impl XdgActivationHandler for FuzzState {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.more.activation
    }

    fn token_created(&mut self, _token: XdgActivationToken, data: XdgActivationTokenData) -> bool {
        self.more
            .activation_calls
            .push(super::more_api::ActivationCall::TokenCreated {
                app_id: data.app_id,
                serial: data.serial.map(|(serial, _)| serial.into()),
                has_surface: data.surface.is_some(),
                from_a_client: data.client_id.is_some(),
            });
        !self.more.reject_tokens
    }

    fn request_activation(
        &mut self,
        token: XdgActivationToken,
        _data: XdgActivationTokenData,
        _surface: WlSurface,
    ) {
        self.more
            .activation_calls
            .push(super::more_api::ActivationCall::Activated(token.to_string()));
    }
}

impl XdgDecorationHandler for FuzzState {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::NewDecoration);
        toplevel.with_pending_state(|state| state.decoration_mode = Some(Mode::ServerSide));
        toplevel.send_configure();
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: Mode) {
        self.xdg.calls.push(XdgCall::RequestMode(mode));
        toplevel.with_pending_state(|state| state.decoration_mode = Some(mode));
        toplevel.send_configure();
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::UnsetMode);
        toplevel.with_pending_state(|state| state.decoration_mode = None);
        toplevel.send_configure();
    }

    fn decoration_destroyed(&mut self, _toplevel: ToplevelSurface) {
        self.xdg.calls.push(XdgCall::DecorationDestroyed);
    }
}

impl XdgForeignHandler for FuzzState {
    fn xdg_foreign_state(&mut self) -> &mut XdgForeignState {
        &mut self.more.foreign
    }
}

impl KeyboardShortcutsInhibitHandler for FuzzState {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.more.keyboard_shortcuts_inhibit
    }
}

impl IdleInhibitHandler for FuzzState {
    fn inhibit(&mut self, surface: WlSurface) {
        self.more
            .idle_calls
            .push(IdleCall::Inhibit(surface.id().protocol_id()));
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        self.more
            .idle_calls
            .push(IdleCall::Uninhibit(surface.id().protocol_id()));
    }
}

impl XdgSystemBellHandler for FuzzState {
    fn ring(&mut self, surface: Option<WlSurface>) {
        self.more
            .bell_calls
            .push(surface.map(|surface| surface.id().protocol_id()));
    }
}

impl ForeignToplevelListHandler for FuzzState {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState {
        &mut self.more.toplevel_list
    }
}
