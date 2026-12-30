// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the feedback a client asks for through the dmabuf object it bound

use super::*;

#[test]
fn a_default_feedback_is_sent_at_once_and_forgotten_when_the_client_destroys_it() {
    let (mut client, state, global) = bound_with_feedback();
    client.messages();

    client.send(DMABUF, GET_DEFAULT_FEEDBACK, &[FEEDBACK]);

    let events = events_of(&mut client, FEEDBACK);
    assert!(
        events.iter().any(|(opcode, _)| *opcode == FEEDBACK_DONE),
        "{events:?}"
    );
    let known = || {
        state.globals[&global.id]
            .known_default_feedbacks
            .lock()
            .unwrap()
            .len()
    };
    assert_eq!(known(), 1);

    client.send(FEEDBACK, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(known(), 0);
}

#[test]
fn the_default_feedbacks_of_a_client_that_disconnects_are_forgotten() {
    let (mut client, state, global) = bound_with_feedback();
    for feedback in FEEDBACK..FEEDBACK + 3 {
        client.send(DMABUF, GET_DEFAULT_FEEDBACK, &[feedback]);
    }
    let known = || {
        state.globals[&global.id]
            .known_default_feedbacks
            .lock()
            .unwrap()
            .len()
    };
    assert_eq!(known(), 3);

    client.disconnect();

    assert_eq!(known(), 0);
}

#[test]
fn a_surface_feedback_is_sent_at_once_and_forgotten_when_the_client_destroys_it() {
    let (mut client, _state, _global) = bound_with_feedback();
    let surface = client.surface();
    client.messages();

    client.send(
        DMABUF,
        GET_SURFACE_FEEDBACK,
        &[FEEDBACK, RawClient::id_of(&surface)],
    );

    assert!(
        events_of(&mut client, FEEDBACK)
            .iter()
            .any(|(opcode, _)| *opcode == FEEDBACK_DONE)
    );
    let instances = || {
        compositor::with_states(&surface, |states| {
            let state = states.data_map.get::<SurfaceDmabufFeedbackState>().unwrap();
            let inner = state.inner.lock().unwrap();
            inner.known_instances.len()
        })
    };
    assert_eq!(instances(), 1);

    client.send(FEEDBACK, DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    assert_eq!(instances(), 0);
}
