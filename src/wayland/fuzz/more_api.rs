// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand, for activation tokens and foreign toplevels

use super::{client::FuzzClient, state::FuzzState};
use crate::wayland::{
    xdg_activation::{XdgActivationToken, XdgActivationTokenData},
    xdg_foreign::XdgForeignHandle,
};

/// What the clients did with activation tokens
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ActivationCall {
    TokenCreated {
        app_id: Option<String>,
        serial: Option<u32>,
        has_surface: bool,
        from_a_client: bool,
    },
    /// A client asked to activate a surface with this token
    Activated(String),
}

impl FuzzClient {
    #[cfg(test)]
    pub(crate) fn activation_calls(&self) -> Vec<ActivationCall> {
        self.state.more.activation_calls.clone()
    }

    /// The compositor refuses the tokens that clients make from now on
    #[cfg(test)]
    pub(crate) fn reject_tokens(&mut self) {
        self.state.more.reject_tokens = true;
    }

    /// The tokens the compositor keeps, as text
    #[cfg(test)]
    pub(crate) fn known_tokens(&self) -> Vec<String> {
        let mut tokens: Vec<_> = self
            .state
            .more
            .activation
            .tokens()
            .map(|(token, _)| token.to_string())
            .collect();
        tokens.sort();
        tokens
    }

    /// The app id of a token the compositor keeps
    #[cfg(test)]
    pub(crate) fn token_app_id(&self, token: &str) -> Option<Option<String>> {
        let token = XdgActivationToken::from(token.to_owned());
        self.state
            .more
            .activation
            .data_for_token(&token)
            .map(|data| data.app_id.clone())
    }

    /// The compositor makes a token of its own
    #[cfg(test)]
    pub(crate) fn make_external_token(&mut self, app_id: &str) -> String {
        let data = XdgActivationTokenData {
            app_id: Some(app_id.to_owned()),
            ..Default::default()
        };
        self.state
            .more
            .activation
            .create_external_token(data)
            .0
            .to_string()
    }

    /// The compositor forgets a token; whether it was there
    #[cfg(test)]
    pub(crate) fn remove_token(&mut self, token: &str) -> bool {
        let token = XdgActivationToken::from(token.to_owned());
        self.state.more.activation.remove_token(&token)
    }

    /// The compositor keeps only the tokens of this app id
    #[cfg(test)]
    pub(crate) fn retain_tokens_of(&mut self, app_id: &str) {
        self.state
            .more
            .activation
            .retain_tokens(|_, data| data.app_id.as_deref() == Some(app_id));
    }

    /// The compositor exports the first toplevel it knows
    #[cfg(test)]
    pub(crate) fn export_first_toplevel(&mut self) -> XdgForeignHandle {
        let toplevel = self.toplevels().remove(0);
        self.state.more.foreign.export_toplevel::<FuzzState>(&toplevel)
    }

    /// The compositor destroys an export of its own
    #[cfg(test)]
    pub(crate) fn unexport(&mut self, handle: XdgForeignHandle) {
        handle.unexport(&mut self.state);
    }

    /// A toplevel of the client, with its first configure sent: the ids of its `wl_surface`, `xdg_surface` and
    /// `xdg_toplevel`
    #[cfg(test)]
    pub(crate) fn new_toplevel_window(&mut self) -> (u32, u32, u32) {
        let wm_base = self.objects_of("xdg_wm_base")[0];
        let surface = self.new_surface();
        let xdg_surface = self.make(wm_base, 2, &[], &[surface]);
        let toplevel = self.make(xdg_surface, 1, &[], &[]);
        self.messages();
        (surface, xdg_surface, toplevel)
    }
}

impl FuzzClient {
    /// The id the next object the client makes will have
    #[cfg(test)]
    pub(crate) fn next_object_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

use std::time::Duration;

use wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind;
use wayland_server::protocol::wl_surface::WlSurface;

use crate::wayland::{
    compositor::with_states,
    presentation::{PresentationFeedbackCachedState, Refresh},
};

impl FuzzClient {
    /// How many presentation feedbacks the surface has, not committed yet and committed
    #[cfg(test)]
    pub(crate) fn feedback_counts(&self, surface: u32) -> (usize, usize) {
        let surface = self.resource::<WlSurface>(surface);
        with_states(&surface, |states| {
            let mut guard = states.cached_state.get::<PresentationFeedbackCachedState>();
            (guard.pending().callbacks.len(), guard.current().callbacks.len())
        })
    }

    /// The compositor presents the committed feedbacks of the surface; gives how many
    #[cfg(test)]
    pub(crate) fn present_feedbacks(
        &mut self,
        surface: u32,
        time: Duration,
        refresh: Refresh,
        seq: u64,
        flags: Kind,
    ) -> usize {
        let callbacks = self.take_feedbacks(surface);
        let count = callbacks.len();
        let output = self.output();
        for callback in callbacks {
            callback.presented(&output, time, refresh, seq, flags);
        }
        count
    }

    /// The compositor discards the committed feedbacks of the surface; gives how many
    #[cfg(test)]
    pub(crate) fn discard_feedbacks(&mut self, surface: u32) -> usize {
        let callbacks = self.take_feedbacks(surface);
        let count = callbacks.len();
        for callback in callbacks {
            callback.discarded();
        }
        count
    }

    #[cfg(test)]
    fn take_feedbacks(
        &self,
        surface: u32,
    ) -> Vec<crate::wayland::presentation::PresentationFeedbackCallback> {
        let surface = self.resource::<WlSurface>(surface);
        with_states(&surface, |states| {
            std::mem::take(
                &mut states
                    .cached_state
                    .get::<PresentationFeedbackCachedState>()
                    .current()
                    .callbacks,
            )
        })
    }
}

impl FuzzClient {
    /// The committed feedbacks of the surface, taken from it
    #[cfg(test)]
    pub(crate) fn take_feedbacks_for_test(
        &self,
        surface: u32,
    ) -> Vec<crate::wayland::presentation::PresentationFeedbackCallback> {
        self.take_feedbacks(surface)
    }
}
