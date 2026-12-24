// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_presentation` through a fake client: when a frame was shown, or was not

use std::time::Duration;

use wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind;

use super::Refresh;
use crate::wayland::{fuzz::client::FuzzClient, wire::events_in};

const PRESENTATION_DESTROY: u16 = 0;
const FEEDBACK: u16 = 1;
const CLOCK_ID: u16 = 0;
const SYNC_OUTPUT: u16 = 0;
const PRESENTED: u16 = 1;
const DISCARDED: u16 = 2;
const COMMIT: u16 = 6;
const SURFACE_DESTROY: u16 = 0;
const VSYNC: u32 = 1;

/// A client with the presentation global
struct Presenting {
    client: FuzzClient,
    presentation: u32,
    surface: u32,
}

impl Presenting {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let presentation = client.objects_of("wp_presentation")[0];
        let surface = client.new_surface();
        client.messages();
        Self {
            client,
            presentation,
            surface,
        }
    }

    /// Asks for feedback and commits it; gives the feedback object
    fn feedback(&mut self) -> u32 {
        let callback = self
            .client
            .make(self.presentation, FEEDBACK, &[self.surface], &[]);
        self.client.send(self.surface, COMMIT, &[]);
        self.client.messages();
        callback
    }

    fn events(&mut self, object: u32) -> Vec<(u16, Vec<u32>)> {
        events_in(&self.client.messages(), object)
    }

    fn present(&mut self, refresh: Refresh) -> usize {
        self.client.present_feedbacks(
            self.surface,
            Duration::new((7 << 32) + 5, 250),
            refresh,
            (3 << 32) + 9,
            Kind::Vsync,
        )
    }
}

#[test]
fn binding_tells_which_clock_the_times_come_from() {
    let mut client = FuzzClient::new();
    client.messages();

    let presentation = client.bind_global_at("wp_presentation", 2);

    assert_eq!(
        events_in(&client.messages(), presentation),
        vec![(CLOCK_ID, vec![1])]
    );
}

#[test]
fn a_feedback_waits_for_the_commit() {
    let mut presenting = Presenting::new();
    presenting
        .client
        .make(presenting.presentation, FEEDBACK, &[presenting.surface], &[]);
    presenting.client.messages();
    assert_eq!(presenting.client.feedback_counts(presenting.surface), (1, 0));

    presenting.client.send(presenting.surface, COMMIT, &[]);
    presenting.client.messages();

    assert_eq!(presenting.client.feedback_counts(presenting.surface), (0, 1));
}

#[test]
fn a_frame_that_was_shown_is_told_with_its_time_its_refresh_and_its_sequence() {
    let mut presenting = Presenting::new();
    let callback = presenting.feedback();

    assert_eq!(
        presenting.present(Refresh::fixed(Duration::from_nanos(16_666_666))),
        1
    );

    let events = presenting.events(callback);
    let outputs = presenting.client.objects_of("wl_output");
    assert_eq!(events.len(), outputs.len() + 1);
    for (event, output) in events.iter().zip(&outputs) {
        assert_eq!(*event, (SYNC_OUTPUT, vec![*output]));
    }
    assert_eq!(
        events.last().unwrap(),
        &(PRESENTED, vec![7, 5, 250, 16_666_666, 3, 9, VSYNC])
    );
}

#[test]
fn a_variable_refresh_is_told_to_a_client_of_version_two_and_as_zero_to_an_older_one() {
    for (version, expected) in [(2, 8_000_000), (1, 0)] {
        let mut client = FuzzClient::new();
        let presentation = client.bind_global_at("wp_presentation", version);
        let surface = client.new_surface();
        let callback = client.make(presentation, FEEDBACK, &[surface], &[]);
        client.send(surface, COMMIT, &[]);
        client.messages();

        client.present_feedbacks(
            surface,
            Duration::from_secs(1),
            Refresh::variable(Duration::from_nanos(8_000_000)),
            1,
            Kind::Vsync,
        );

        let events = events_in(&client.messages(), callback);
        assert_eq!(events.last().unwrap().1[3], expected, "version {version}");
    }
}

#[test]
fn an_unknown_refresh_is_told_as_zero() {
    let mut presenting = Presenting::new();
    let callback = presenting.feedback();

    presenting.present(Refresh::Unknown);

    assert_eq!(presenting.events(callback).last().unwrap().1[3], 0);
}

#[test]
fn a_frame_that_was_not_shown_is_discarded() {
    let mut presenting = Presenting::new();
    let callback = presenting.feedback();

    assert_eq!(presenting.client.discard_feedbacks(presenting.surface), 1);

    assert_eq!(presenting.events(callback), vec![(DISCARDED, vec![])]);
    assert_eq!(presenting.client.feedback_counts(presenting.surface), (0, 0));
}

#[test]
fn a_feedback_that_a_newer_commit_supersedes_is_discarded() {
    let mut presenting = Presenting::new();
    let first = presenting.feedback();

    let second = presenting.feedback();

    let messages = presenting.client.messages();
    assert_eq!(events_in(&messages, first), vec![]);
    assert_eq!(presenting.client.feedback_counts(presenting.surface), (0, 1));
    let _ = second;
}

#[test]
fn a_commit_with_no_feedback_keeps_the_one_that_waits() {
    let mut presenting = Presenting::new();
    let callback = presenting.feedback();

    presenting.client.send(presenting.surface, COMMIT, &[]);

    assert_eq!(presenting.events(callback), vec![]);
    assert_eq!(presenting.client.feedback_counts(presenting.surface), (0, 1));
}

#[test]
fn a_surface_that_is_destroyed_discards_the_feedbacks_that_were_not_presented() {
    let mut presenting = Presenting::new();
    let callback = presenting.feedback();

    presenting.client.send(presenting.surface, SURFACE_DESTROY, &[]);

    assert_eq!(presenting.events(callback), vec![(DISCARDED, vec![])]);
}

#[test]
fn a_feedback_taken_before_the_surface_is_destroyed_is_discarded_when_presented() {
    let mut presenting = Presenting::new();
    let callback = presenting.feedback();
    let taken = presenting.client.take_feedbacks_for_test(presenting.surface);
    presenting.client.send(presenting.surface, SURFACE_DESTROY, &[]);
    presenting.client.messages();

    let output = presenting.client.output();
    for feedback in taken {
        assert_eq!(feedback.clk_id(), 1);
        feedback.presented(&output, Duration::from_secs(1), Refresh::Unknown, 0, Kind::Vsync);
    }

    assert_eq!(presenting.events(callback), vec![(DISCARDED, vec![])]);
}

#[test]
fn the_presentation_can_be_destroyed() {
    let mut presenting = Presenting::new();

    presenting
        .client
        .send(presenting.presentation, PRESENTATION_DESTROY, &[]);
    presenting.client.messages();

    assert_eq!(presenting.client.protocol_error(), None);
}

// The cap of `cached.rs`, written again so that a change of it is seen.
const CAP: usize = 1024;

#[test]
fn feedbacks_past_the_cap_discard_the_oldest_and_keep_the_newest() {
    let mut presenting = Presenting::new();
    let callbacks: Vec<u32> = (0..CAP + 3)
        .map(|_| {
            presenting
                .client
                .make(presenting.presentation, FEEDBACK, &[presenting.surface], &[])
        })
        .collect();

    assert_eq!(presenting.client.feedback_counts(presenting.surface), (CAP, 0));
    let messages = presenting.client.messages();
    assert_eq!(presenting.client.protocol_error(), None);
    for kept in &callbacks[3..] {
        assert!(events_in(&messages, *kept).is_empty(), "feedback {kept}");
    }
    for discarded in &callbacks[..3] {
        assert_eq!(
            events_in(&messages, *discarded),
            vec![(DISCARDED, vec![])],
            "feedback {discarded}"
        );
    }
}

#[test]
fn feedbacks_up_to_the_cap_are_all_kept() {
    let mut presenting = Presenting::new();
    for _ in 0..CAP {
        presenting
            .client
            .make(presenting.presentation, FEEDBACK, &[presenting.surface], &[]);
    }

    assert_eq!(presenting.client.feedback_counts(presenting.surface), (CAP, 0));
    assert_eq!(presenting.client.protocol_error(), None);
}
