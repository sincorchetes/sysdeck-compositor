// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The grabs of a drag: one started by a finger, the place the target is told, how a drag is cancelled

use wayland_server::protocol::wl_data_source::WlDataSource;
use wayland_server::protocol::wl_surface::WlSurface;

use super::{dnd::*, focused::offer_of, *};
use crate::{
    input::dnd::DnDGrab,
    wayland::{
        fuzz::{FuzzState, selection::Call},
        wire::string_words,
    },
};

const GET_TOUCH: u16 = 2;
const TOUCH_FRAME: u16 = 3;
const TOUCH_MOTION: u16 = 2;

/// A client with a drag that it started from the touch point it put down
struct TouchDrag {
    clip: Clip,
    surface: u32,
    device: u32,
    source: u32,
    touch: u32,
}

impl TouchDrag {
    fn start() -> Self {
        let mut clip = Clip::new();
        let surface = clip.client.focus_selection();
        let device = clip.device(&DATA_DEVICE);
        let source = clip.source(&DATA_DEVICE, &["text/plain"]);
        clip.client.send(source, SOURCE_SET_ACTIONS, &[COPY | MOVE]);
        let seat = clip.client.objects_of("wl_seat")[0];
        let touch = clip.client.make(seat, GET_TOUCH, &[], &[]);
        clip.client.touch_down(surface, 1, 5.0, 5.0, 20);
        clip.client.send(device, START_DRAG, &[source, surface, 0, 20]);
        clip.client.messages();
        Self {
            clip,
            surface,
            device,
            source,
            touch,
        }
    }

    fn moves(&mut self, x: u32, y: u32) -> Vec<crate::wayland::wire::Message> {
        self.clip
            .client
            .touch_moves(self.surface, 1, f64::from(x), f64::from(y));
        self.clip.client.messages()
    }

    fn enter(&mut self) -> u32 {
        let messages = self.moves(6, 7);
        offer_of(&DATA_DEVICE, &events_in(&messages, self.device)).expect("an offer")
    }

    fn accept(&mut self, offer: u32, action: u32) {
        let mut words = vec![1];
        words.extend(string_words("text/plain"));
        self.clip.client.send(offer, OFFER_ACCEPT, &words);
        self.clip
            .client
            .send(offer, OFFER_SET_ACTIONS, &[COPY | MOVE, action]);
        self.clip.client.messages();
    }
}

#[test]
fn a_finger_that_moves_over_the_surface_gives_the_target_the_offer_and_then_the_motion() {
    let mut drag = TouchDrag::start();

    let messages = drag.moves(6, 7);
    let events = events_in(&messages, drag.device);
    let offer = offer_of(&DATA_DEVICE, &events).expect("an offer");
    assert_eq!(events[1].0, DEVICE_ENTER);
    assert_eq!(events[1].1[1..], [drag.surface, fixed(6), fixed(7), offer]);

    let messages = drag.moves(8, 9);
    assert_eq!(
        events_in(&messages, drag.device),
        // the time of the touch motion is 8 milliseconds
        vec![(DEVICE_MOTION, vec![8, fixed(8), fixed(9)])]
    );
}

#[test]
fn a_finger_that_goes_up_over_an_accepting_target_drops_on_it() {
    let mut drag = TouchDrag::start();
    let offer = drag.enter();
    drag.accept(offer, COPY);

    drag.clip.client.touch_up(1, 21);

    let messages = drag.clip.client.messages();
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
    let targets = drag.clip.client.drop_targets();
    assert_eq!(targets.len(), 1);
    assert!(
        targets[0]
            .as_deref()
            .is_some_and(|target| target.starts_with("DndTarget::Touch"))
    );
}

#[test]
fn a_touch_that_is_cancelled_cancels_the_drag() {
    let mut drag = TouchDrag::start();
    drag.enter();

    drag.clip.client.touch_cancel();

    let messages = drag.clip.client.messages();
    assert_eq!(
        events_in(&messages, drag.source),
        vec![(SOURCE_ACTION, vec![0]), (SOURCE_CANCELLED, vec![])]
    );
    assert_eq!(drag.clip.client.selection_calls(), vec![Call::DragCancelled]);
}

#[test]
fn the_frames_of_the_touch_still_reach_the_client_during_a_drag() {
    let mut drag = TouchDrag::start();
    drag.clip.client.touch_frame();
    drag.clip.client.messages();
    drag.clip.client.touch_moves(drag.surface, 1, 6.0, 7.0);

    drag.clip.client.touch_frame();

    let messages = drag.clip.client.messages();
    let codes: Vec<_> = events_in(&messages, drag.touch)
        .iter()
        .map(|(opcode, _)| *opcode)
        .collect();
    assert!(codes.contains(&TOUCH_MOTION), "{codes:?}");
    assert_eq!(codes.last(), Some(&TOUCH_FRAME));
}

#[test]
fn the_place_the_target_is_told_is_relative_to_the_corner_of_its_surface() {
    let mut drag = Drag::start(true, 10);

    drag.clip
        .client
        .pointer_moves_over(drag.surface, (10.0, 20.0), (15.0, 27.0));

    let messages = drag.clip.client.messages();
    let events = events_in(&messages, drag.device);
    let (_, words) = events
        .iter()
        .find(|(opcode, _)| *opcode == DEVICE_ENTER)
        .expect("an enter");
    assert_eq!(words[2..4], [fixed(5), fixed(7)]);
}

#[test]
fn a_drag_whose_grab_is_taken_away_is_cancelled() {
    let mut drag = Drag::start(true, 10);
    drag.enter();

    drag.clip.client.with_pointer(|pointer, data| {
        pointer.unset_grab(
            data,
            crate::utils::Serial::from(30),
            crate::backend::input::InputTime::from_millis(1),
        );
    });

    let messages = drag.clip.client.messages();
    assert_eq!(
        events_in(&messages, drag.source),
        vec![(SOURCE_ACTION, vec![0]), (SOURCE_CANCELLED, vec![])]
    );
    assert_eq!(drag.clip.client.selection_calls(), vec![Call::DragCancelled]);
}

#[test]
fn a_drop_on_a_surface_gives_the_handler_that_surface_and_the_grab_can_be_printed() {
    let mut drag = Drag::start(true, 10);
    let offer = drag.enter();
    drag.accept(offer, COPY);
    let text = drag.clip.client.with_pointer(|pointer, _| {
        pointer.with_grab(|_, grab| {
            format!(
                "{:?}",
                grab.downcast_ref::<DnDGrab<FuzzState, WlDataSource, WlSurface>>()
                    .expect("the grab of a drag")
            )
        })
    });
    let text = text.unwrap();
    assert!(text.starts_with("DnDGrab"), "{text}");

    drag.release();

    let targets = drag.clip.client.drop_targets();
    assert_eq!(targets.len(), 1);
    assert!(
        targets[0]
            .as_deref()
            .is_some_and(|target| target.starts_with("DndTarget::Pointer"))
    );
}
