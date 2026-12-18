// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Drag and drop: the client starts a drag from its own surface and the same client is the target

use super::{focused::offer_of, *};
use crate::wayland::{fuzz::selection::Call, wire::string_words};

pub(super) const START_DRAG: u16 = 0;
pub(super) const SOURCE_SET_ACTIONS: u16 = 2;
pub(super) const OFFER_ACCEPT: u16 = 0;
pub(super) const OFFER_FINISH: u16 = 3;
pub(super) const OFFER_SET_ACTIONS: u16 = 4;
pub(super) const DEVICE_ENTER: u16 = 1;
pub(super) const DEVICE_LEAVE: u16 = 2;
pub(super) const DEVICE_MOTION: u16 = 3;
pub(super) const DEVICE_DROP: u16 = 4;
pub(super) const OFFER_SOURCE_ACTIONS: u16 = 1;
pub(super) const OFFER_ACTION: u16 = 2;
pub(super) const SOURCE_TARGET: u16 = 0;
pub(super) const SOURCE_SEND: u16 = 1;
pub(super) const SOURCE_CANCELLED: u16 = 2;
pub(super) const SOURCE_DROP_PERFORMED: u16 = 3;
pub(super) const SOURCE_FINISHED: u16 = 4;
pub(super) const SOURCE_ACTION: u16 = 5;
pub(super) const COPY: u32 = 1;
pub(super) const MOVE: u32 = 2;
pub(super) const INVALID_FINISH: u32 = 0;

/// The number a position is on the wire: a fixed point with 8 bits of fraction
pub(super) fn fixed(value: u32) -> u32 {
    value * 256
}

/// A client with a drag that it started from the grab of its pointer
pub(super) struct Drag {
    pub(super) clip: Clip,
    pub(super) surface: u32,
    pub(super) device: u32,
    pub(super) source: u32,
}

impl Drag {
    /// A drag of a source with `text/plain` that allows copy and move, started with this serial
    pub(super) fn start(pressed: bool, serial: u32) -> Self {
        let mut clip = Clip::new();
        let surface = clip.client.focus_selection();
        let device = clip.device(&DATA_DEVICE);
        let source = clip.source(&DATA_DEVICE, &["text/plain"]);
        clip.client.send(source, SOURCE_SET_ACTIONS, &[COPY | MOVE]);
        clip.client.pointer_moves(surface, 5.0, 5.0);
        if pressed {
            clip.client.pointer_button(true, 10);
        }
        clip.client
            .send(device, START_DRAG, &[source, surface, 0, serial]);
        clip.client.messages();
        Self {
            clip,
            surface,
            device,
            source,
        }
    }

    /// The pointer moves over the surface; gives what the device and the other objects were sent
    pub(super) fn moves(&mut self, x: u32, y: u32) -> Vec<crate::wayland::wire::Message> {
        self.clip
            .client
            .pointer_moves(self.surface, f64::from(x), f64::from(y));
        self.clip.client.messages()
    }

    /// The pointer enters the surface; gives the offer of the drag
    pub(super) fn enter(&mut self) -> u32 {
        let messages = self.moves(6, 7);
        offer_of(&DATA_DEVICE, &events_in(&messages, self.device)).expect("an offer")
    }

    /// The target accepts `text/plain` and picks an action
    pub(super) fn accept(&mut self, offer: u32, action: u32) {
        let mut words = vec![1];
        words.extend(string_words("text/plain"));
        self.clip.client.send(offer, OFFER_ACCEPT, &words);
        self.clip
            .client
            .send(offer, OFFER_SET_ACTIONS, &[COPY | MOVE, action]);
        self.clip.client.messages();
    }

    pub(super) fn release(&mut self) -> Vec<crate::wayland::wire::Message> {
        self.clip.client.pointer_button(false, 11);
        self.clip.client.messages()
    }
}

#[test]
fn a_drag_offers_the_source_to_the_surface_the_pointer_enters() {
    let mut drag = Drag::start(true, 10);

    let messages = drag.moves(6, 7);

    let events = events_in(&messages, drag.device);
    let offer = offer_of(&DATA_DEVICE, &events).expect("an offer");
    assert_eq!(events[0], (DATA_DEVICE.data_offer, vec![offer]));
    let (opcode, words) = &events[1];
    assert_eq!(*opcode, DEVICE_ENTER);
    assert_eq!(words[1..], [drag.surface, fixed(6), fixed(7), offer]);
    let offer_events = events_in(&messages, offer);
    assert_eq!(mime_types(&offer_events), vec!["text/plain"]);
    assert!(offer_events.contains(&(OFFER_SOURCE_ACTIONS, vec![COPY | MOVE])));
}

#[test]
fn the_pointer_moving_over_the_surface_tells_the_device() {
    let mut drag = Drag::start(true, 10);
    drag.enter();

    let messages = drag.moves(8, 9);

    assert_eq!(
        events_in(&messages, drag.device),
        vec![(DEVICE_MOTION, vec![1, fixed(8), fixed(9)])]
    );
}

#[test]
fn a_drag_needs_the_button_the_serial_belongs_to() {
    let mut drag = Drag::start(false, 10);

    let messages = drag.moves(6, 7);

    assert_eq!(events_in(&messages, drag.device), vec![]);
}

#[test]
fn a_drag_with_another_serial_does_not_start() {
    let mut drag = Drag::start(true, 99);

    let messages = drag.moves(6, 7);

    assert_eq!(events_in(&messages, drag.device), vec![]);
    assert_eq!(events_in(&messages, drag.source), vec![]);
}

#[test]
fn accepting_and_choosing_an_action_tell_the_source_and_the_offer() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();
    let mut words = vec![1];
    words.extend(string_words("text/plain"));

    drag.clip.client.send(offer, OFFER_ACCEPT, &words);
    drag.clip
        .client
        .send(offer, OFFER_SET_ACTIONS, &[COPY | MOVE, MOVE]);

    let messages = drag.clip.client.messages();
    assert_eq!(
        events_in(&messages, drag.source),
        vec![
            (SOURCE_TARGET, string_words("text/plain")),
            (SOURCE_ACTION, vec![MOVE])
        ]
    );
    assert_eq!(events_in(&messages, offer), vec![(OFFER_ACTION, vec![MOVE])]);
}

#[test]
fn letting_go_over_an_accepting_target_drops_and_the_target_finishes() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();
    drag.accept(offer, COPY);

    let messages = drag.release();

    assert_eq!(
        events_in(&messages, drag.device),
        vec![(DEVICE_DROP, vec![]), (DEVICE_LEAVE, vec![])]
    );
    assert_eq!(
        events_in(&messages, drag.source),
        vec![(SOURCE_DROP_PERFORMED, vec![])]
    );
    assert_eq!(
        drag.clip.client.selection_calls(),
        vec![Call::Dropped { validated: true }]
    );

    let _data = drag.clip.receive(&DATA_DEVICE, offer, "text/plain");
    let sent = drag.clip.events(drag.source);
    assert_eq!(sent, vec![(SOURCE_SEND, string_words("text/plain"))]);

    drag.clip.client.send(offer, OFFER_FINISH, &[]);
    assert_eq!(drag.clip.events(drag.source), vec![(SOURCE_FINISHED, vec![])]);
}

#[test]
fn letting_go_over_a_target_that_accepted_nothing_cancels_the_source() {
    let mut drag = Drag::start(true, 10);
    drag.enter();

    let messages = drag.release();

    assert_eq!(
        events_in(&messages, drag.source),
        vec![(SOURCE_ACTION, vec![0]), (SOURCE_CANCELLED, vec![])]
    );
    assert_eq!(
        drag.clip.client.selection_calls(),
        vec![Call::Dropped { validated: false }]
    );
}

#[test]
fn finishing_without_an_action_is_a_protocol_error() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();
    drag.release();

    drag.clip.client.send(offer, OFFER_FINISH, &[]);

    assert_eq!(drag.clip.client.protocol_error(), Some((offer, INVALID_FINISH)));
}

#[test]
fn a_target_cannot_receive_a_type_the_source_does_not_offer() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();
    drag.accept(offer, COPY);

    let _read = drag.clip.receive(&DATA_DEVICE, offer, "image/png");

    assert_eq!(drag.clip.events(drag.source), vec![]);
}
