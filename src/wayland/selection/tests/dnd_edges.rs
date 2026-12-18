// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The corners of drag and drop: what is sent when nothing was agreed, when the source changes its mind

use super::{dnd::*, *};
use crate::wayland::fuzz::selection::Call;

const OFFER_DESTROY: u16 = 2;

#[test]
fn destroying_an_offer_after_the_drop_without_finishing_cancels_the_source() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();
    drag.accept(offer, COPY);
    drag.release();

    drag.clip.client.send(offer, OFFER_DESTROY, &[]);

    assert_eq!(drag.clip.events(drag.source), vec![(SOURCE_CANCELLED, vec![])]);
}

#[test]
fn nothing_is_dropped_on_a_target_that_chose_no_action() {
    let mut drag = Drag::start(true, 10);
    drag.enter();

    let messages = drag.release();

    assert_eq!(events_in(&messages, drag.device), vec![(DEVICE_LEAVE, vec![])]);
}

#[test]
fn a_source_that_changes_its_actions_tells_the_offer_on_the_next_move() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();

    drag.clip.client.send(drag.source, SOURCE_SET_ACTIONS, &[COPY]);
    let messages = drag.moves(8, 9);

    assert_eq!(
        events_in(&messages, offer),
        vec![(OFFER_SOURCE_ACTIONS, vec![COPY])]
    );
    let again = drag.moves(9, 9);
    assert_eq!(events_in(&again, offer), vec![]);
}

#[test]
fn an_action_the_source_does_not_allow_is_not_chosen() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();
    drag.clip.client.send(drag.source, SOURCE_SET_ACTIONS, &[COPY]);
    drag.clip.client.messages();

    drag.clip.client.send(offer, OFFER_SET_ACTIONS, &[MOVE, MOVE]);

    let messages = drag.clip.client.messages();
    assert_eq!(events_in(&messages, offer), vec![]);
    assert_eq!(events_in(&messages, drag.source), vec![]);
}

#[test]
fn a_drag_without_a_source_drops_on_its_own_surface_without_an_offer() {
    let mut clip = Clip::new();
    let surface = clip.client.focus_selection();
    let device = clip.device(&DATA_DEVICE);
    clip.client.messages();
    clip.client.pointer_moves(surface, 5.0, 5.0);
    clip.client.pointer_button(true, 10);
    clip.client.send(device, START_DRAG, &[0, surface, 0, 10]);
    clip.client.messages();

    clip.client.pointer_moves(surface, 6.0, 7.0);
    let entered = events_in(&clip.client.messages(), device);
    let [(opcode, words)] = entered.as_slice() else {
        panic!("one event, not {entered:?}");
    };
    assert_eq!(*opcode, DEVICE_ENTER);
    assert_eq!(words[1..], [surface, fixed(6), fixed(7), 0]);

    clip.client.pointer_button(false, 11);
    assert_eq!(
        clip.client.messages().len(),
        2,
        "the device is told of the drop and then of the leave"
    );
    assert_eq!(
        clip.client.selection_calls(),
        vec![Call::Dropped { validated: false }]
    );
}
