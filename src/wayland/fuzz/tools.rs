// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The protocols of the tools around the desktop (clipboard managers, lock screens, input methods, sandboxes)
//! and the buffers of the GPU

use wayland_server::{DisplayHandle, Resource, protocol::wl_surface::WlSurface};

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
        session_lock::SessionLockManagerState,
        virtual_keyboard::{VirtualKeyboardHandler, VirtualKeyboardManagerState},
    },
};

/// The states the compositor keeps for these protocols
pub(super) struct Tools {
    pub(super) session_lock: SessionLockManagerState,
    pub(super) dmabuf: DmabufState,
    /// The security contexts the clients committed
    pub(super) contexts: Vec<SecurityContext>,
    /// What the virtual keyboards did, oldest first
    pub(super) keyboards: Vec<super::virtual_keyboard::KeyboardSeen>,
    /// What the compositor was told about the popups of the input method, oldest first
    pub(super) popups: Vec<PopupCall>,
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
            contexts: Vec::new(),
            keyboards: Vec::new(),
            popups: Vec::new(),
        }
    }
}

/// What the compositor was told about a popup of the input method
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PopupCall {
    New(PopupSeen),
    Dismissed(PopupSeen),
    Repositioned(PopupSeen),
}

/// A popup as the compositor saw it when it was told
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PopupSeen {
    pub(crate) surface: u32,
    /// The parent surface and the geometry the compositor gave for it
    pub(crate) parent: Option<(u32, Rectangle<i32, Logical>)>,
    /// The area of the text cursor that the popup must not cover
    pub(crate) cursor_area: Rectangle<i32, Logical>,
}

/// The geometry the compositor of the fuzzer gives to every parent of a popup
pub(crate) fn parent_geometry() -> Rectangle<i32, Logical> {
    Rectangle::new((10, 20).into(), (300, 200).into())
}

fn seen(popup: &PopupSurface) -> PopupSeen {
    PopupSeen {
        surface: Resource::id(popup.wl_surface()).protocol_id(),
        parent: popup
            .get_parent()
            .map(|parent| (Resource::id(&parent.surface).protocol_id(), parent.location)),
        cursor_area: popup.text_input_rectangle(),
    }
}

impl InputMethodHandler for FuzzState {
    fn new_popup(&mut self, surface: PopupSurface) {
        self.tools.popups.push(PopupCall::New(seen(&surface)));
    }

    fn dismiss_popup(&mut self, surface: PopupSurface) {
        self.tools.popups.push(PopupCall::Dismissed(seen(&surface)));
    }

    fn popup_repositioned(&mut self, surface: PopupSurface) {
        self.tools.popups.push(PopupCall::Repositioned(seen(&surface)));
    }

    fn parent_geometry(&self, _parent: &WlSurface) -> Rectangle<i32, Logical> {
        parent_geometry()
    }
}

impl VirtualKeyboardHandler for FuzzState {
    fn process_virtual_keyboard_event(
        &mut self,
        event: crate::backend::input::InputEvent<crate::wayland::virtual_keyboard::VirtualKeyboardBackend>,
    ) {
        self.note_virtual_keyboard(event);
    }
}

impl SecurityContextHandler for FuzzState {
    fn context_created(&mut self, _source: SecurityContextListenerSource, context: SecurityContext) {
        self.tools.contexts.push(context);
    }
}

impl DmabufHandler for FuzzState {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.tools.dmabuf
    }

    fn dmabuf_imported(&mut self, _global: &DmabufGlobal, _dmabuf: Dmabuf, notifier: ImportNotifier) {
        let _ = notifier.successful::<FuzzState>();
    }
}
