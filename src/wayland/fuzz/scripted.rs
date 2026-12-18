// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand, for the tests that need a protocol in a known state

use wayland_server::{Resource, backend::protocol::Interface};

use super::client::FuzzClient;
use crate::wayland::{buffer::raw_registry, wire::Message};

const REGISTRY: u32 = 2;
const REGISTRY_BIND: u16 = 0;

impl FuzzClient {
    #[cfg(test)]
    pub(crate) fn interfaces_offered(&self) -> Vec<&str> {
        self.globals
            .iter()
            .map(|global| global.interface.as_str())
            .collect()
    }

    /// Binds the global of `interface` at its newest version and returns the id of the new object
    #[cfg(test)]
    pub(crate) fn bind_global(&mut self, interface: &str) -> u32 {
        self.bind_global_at(interface, u32::MAX)
    }

    /// Binds the global of `interface` at `version`, or at the newest one the compositor has if that is lower
    #[cfg(test)]
    pub(crate) fn bind_global_at(&mut self, interface: &str, version: u32) -> u32 {
        let global = self
            .globals
            .iter()
            .find(|global| global.interface == interface)
            .unwrap_or_else(|| panic!("{interface} is not offered"))
            .clone();
        let id = self.next_id;
        self.next_id += 1;
        let words = raw_registry::bind_words(global.name, interface, version.min(global.version), id);
        self.write(REGISTRY, REGISTRY_BIND, &words, &[]);
        id
    }

    /// Sends one request that makes an object and returns the id of the new object
    #[cfg(test)]
    pub(crate) fn make(&mut self, object: u32, opcode: u16, before: &[u32], after: &[u32]) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let words: Vec<u32> = [before, &[id], after].concat();
        self.write(object, opcode, &words, &[]);
        id
    }

    /// Sends one request
    #[cfg(test)]
    pub(crate) fn send(&mut self, object: u32, opcode: u16, words: &[u32]) {
        self.write(object, opcode, words, &[]);
    }

    /// What the compositor wrote since the last call
    #[cfg(test)]
    pub(crate) fn messages(&mut self) -> Vec<Message> {
        self.read()
    }

    /// The protocol error the compositor ended the connection with, if it did
    #[cfg(test)]
    pub(crate) fn protocol_error(&mut self) -> Option<(u32, u32)> {
        self.read().into_iter().find_map(|message| match message {
            Message::ProtocolError { object, code } => Some((object, code)),
            Message::Event { .. } => None,
        })
    }

    /// The compositor's side of the object the client knows by `id`
    #[cfg(test)]
    pub(crate) fn resource<I: Resource + 'static>(&self, id: u32) -> I {
        self.client
            .object_from_protocol_id::<I>(&self.display.handle(), id)
            .unwrap_or_else(|_| panic!("no object {id} of {}", interface_name::<I>()))
    }
}

#[cfg(test)]
fn interface_name<I: Resource>() -> &'static str {
    let interface: &Interface = I::interface();
    interface.name
}

impl FuzzClient {
    /// Whether the compositor still has the object the client knows by `id`
    #[cfg(test)]
    pub(crate) fn has_object<I: Resource + 'static>(&self, id: u32) -> bool {
        self.client
            .object_from_protocol_id::<I>(&self.display.handle(), id)
            .is_ok()
    }

    /// The ids of the objects of `interface` the client has, oldest first
    #[cfg(test)]
    pub(crate) fn objects_of(&self, interface: &str) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .objects()
            .unwrap_or_default()
            .into_iter()
            .filter(|object| object.interface.name == interface)
            .map(|object| object.id)
            .collect();
        ids.sort_unstable();
        ids
    }
}

impl FuzzClient {
    /// Makes the compositor answer the next frames the way `result` says
    #[cfg(test)]
    pub(crate) fn capture_will(&mut self, result: super::CaptureResult) {
        self.state.capture.result = result;
    }

    /// The frames the compositor was asked to capture, with what each had
    #[cfg(test)]
    pub(crate) fn captured(&self) -> Vec<super::SeenFrame> {
        self.state.capture.seen.clone()
    }
}

impl FuzzClient {
    /// Sends a request that makes an object and carries file descriptors; returns the id of the new object
    #[cfg(test)]
    pub(crate) fn make_with_fds(
        &mut self,
        object: u32,
        opcode: u16,
        before: &[u32],
        after: &[u32],
        fds: &[std::os::fd::OwnedFd],
    ) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let words: Vec<u32> = [before, &[id], after].concat();
        self.write(object, opcode, &words, fds);
        id
    }
}

impl FuzzClient {
    /// Makes the compositor refuse every source it is asked to capture
    #[cfg(test)]
    pub(crate) fn refuse_captures(&mut self) {
        self.state.capture.refuse = true;
    }

    /// What the frames the compositor holds have now: the buffer and the damage they carry
    #[cfg(test)]
    pub(crate) fn held_frames(&self) -> Vec<super::SeenFrame> {
        self.state
            .capture
            .held
            .iter()
            .map(|frame| super::SeenFrame {
                session: None,
                buffer: wayland_server::Resource::id(&frame.buffer()).protocol_id(),
                damage: frame.damage(),
            })
            .collect()
    }
}

impl FuzzClient {
    /// A reference to each session the compositor was given
    #[cfg(test)]
    pub(crate) fn session_refs(&self) -> Vec<crate::wayland::image_copy_capture::SessionRef> {
        self.state
            .capture
            .sessions
            .iter()
            .map(crate::wayland::image_copy_capture::Session::as_ref)
            .collect()
    }

    /// The sessions the compositor was given, taken from it: dropping them stops them
    #[cfg(test)]
    pub(crate) fn take_sessions(&mut self) -> Vec<crate::wayland::image_copy_capture::Session> {
        std::mem::take(&mut self.state.capture.sessions)
    }

    /// A reference to each cursor session the compositor was given
    #[cfg(test)]
    pub(crate) fn cursor_session_refs(&self) -> Vec<crate::wayland::image_copy_capture::CursorSessionRef> {
        self.state
            .capture
            .cursor_sessions
            .iter()
            .map(crate::wayland::image_copy_capture::CursorSession::as_ref)
            .collect()
    }

    /// The cursor sessions the compositor was given, taken from it: dropping them stops them
    #[cfg(test)]
    pub(crate) fn take_cursor_sessions(&mut self) -> Vec<crate::wayland::image_copy_capture::CursorSession> {
        std::mem::take(&mut self.state.capture.cursor_sessions)
    }

    /// How many frames, sessions and cursor sessions the clients destroyed
    #[cfg(test)]
    pub(crate) fn destroyed(&self) -> super::Destroyed {
        self.state.capture.destroyed
    }

    /// How many sessions and cursor sessions the state of the protocol lists
    #[cfg(test)]
    pub(crate) fn listed_sessions(&mut self) -> (usize, usize) {
        use crate::wayland::image_copy_capture::ImageCopyCaptureHandler;
        let state = self.state.image_copy_capture_state();
        (state.sessions().len(), state.cursor_sessions().len())
    }
}

impl FuzzClient {
    /// The frames the compositor holds, to call what the compositor calls on them
    #[cfg(test)]
    pub(crate) fn take_held(&mut self) -> Vec<crate::wayland::image_copy_capture::Frame> {
        std::mem::take(&mut self.state.capture.held)
    }

    /// Takes the sessions that are gone out of the lists of the protocol, as the compositor does now and then
    #[cfg(test)]
    pub(crate) fn clean_up_sessions(&mut self) {
        use crate::wayland::image_copy_capture::ImageCopyCaptureHandler;
        self.state.image_copy_capture_state().cleanup();
    }
}
