// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The protocols of the tools around the desktop (clipboard managers, lock screens, input methods, sandboxes)
//! and the buffers of the GPU

use wayland_server::{DisplayHandle, protocol::wl_surface::WlSurface};

use super::state::FuzzState;
use crate::{
    backend::allocator::{Format, Fourcc, Modifier, dmabuf::Dmabuf},
    utils::{Logical, Rectangle},
    wayland::{
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        input_method::{InputMethodHandler, InputMethodManagerState, PopupSurface},
        security_context::{
            SecurityContext, SecurityContextHandler, SecurityContextListenerSource, SecurityContextState,
        },
        session_lock::{SessionLockHandler, SessionLockManagerState, SessionLocker},
        virtual_keyboard::{VirtualKeyboardHandler, VirtualKeyboardManagerState},
    },
};

/// The states the compositor keeps for these protocols
pub(super) struct Tools {
    pub(super) session_lock: SessionLockManagerState,
    pub(super) dmabuf: DmabufState,
}

impl Tools {
    pub(super) fn new(display: &DisplayHandle) -> Self {
        // the globals that are only offered: they stay in the display after their states drop
        InputMethodManagerState::new::<FuzzState, _>(display, |_| true);
        VirtualKeyboardManagerState::new::<FuzzState, _>(display, |_| true);
        SecurityContextState::new::<FuzzState, _>(display, |_| true);

        let mut dmabuf = DmabufState::new();
        dmabuf.create_global::<FuzzState>(
            display,
            [Format {
                code: Fourcc::Argb8888,
                modifier: Modifier::Linear,
            }],
        );
        Self {
            session_lock: SessionLockManagerState::new::<FuzzState, _>(display, |_| true),
            dmabuf,
        }
    }
}

impl SessionLockHandler for FuzzState {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.tools.session_lock
    }

    fn lock(&mut self, confirmation: SessionLocker) {
        confirmation.lock();
    }

    fn unlock(&mut self) {}

    fn new_surface(
        &mut self,
        _surface: crate::wayland::session_lock::LockSurface,
        _output: wayland_server::protocol::wl_output::WlOutput,
    ) {
    }
}

impl InputMethodHandler for FuzzState {
    fn new_popup(&mut self, _surface: PopupSurface) {}

    fn dismiss_popup(&mut self, _surface: PopupSurface) {}

    fn popup_repositioned(&mut self, _surface: PopupSurface) {}

    fn parent_geometry(&self, _parent: &WlSurface) -> Rectangle<i32, Logical> {
        Rectangle::default()
    }
}

impl VirtualKeyboardHandler for FuzzState {
    fn process_virtual_keyboard_event(
        &mut self,
        _event: crate::backend::input::InputEvent<crate::wayland::virtual_keyboard::VirtualKeyboardBackend>,
    ) {
    }
}

impl SecurityContextHandler for FuzzState {
    fn context_created(&mut self, _source: SecurityContextListenerSource, _context: SecurityContext) {}
}

impl DmabufHandler for FuzzState {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.tools.dmabuf
    }

    fn dmabuf_imported(&mut self, _global: &DmabufGlobal, _dmabuf: Dmabuf, notifier: ImportNotifier) {
        let _ = notifier.successful::<FuzzState>();
    }
}
