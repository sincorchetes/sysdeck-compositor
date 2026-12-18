// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A client sets the clipboard or the primary selection, as the client that has the keyboard focus

use super::*;
use crate::wayland::{fuzz::selection::Call, selection::SelectionTarget, wire::string_of};

/// The offer a device was given in `events`, if it was
pub(super) fn offer_of(protocol: &Protocol, events: &[(u16, Vec<u32>)]) -> Option<u32> {
    events
        .iter()
        .find(|(opcode, _)| *opcode == protocol.data_offer)
        .map(|(_, words)| words[0])
}

/// The tests of a protocol that only the client with the focus can use
macro_rules! focused_tests {
    ($name:ident, $protocol:expr, $target:expr) => {
        mod $name {
            use super::*;

            const P: Protocol = $protocol;
            const TARGET: SelectionTarget = $target;

            /// A focused client with a device
            fn with_device() -> (Clip, u32) {
                let mut clip = Clip::new();
                clip.client.focus_selection();
                let device = clip.device(&P);
                clip.client.messages();
                (clip, device)
            }

            #[test]
            fn setting_the_selection_tells_the_compositor_and_offers_it_to_the_client() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain", "text/html"]);

                clip.set(&P, device, source);

                assert_eq!(
                    clip.client.selection_calls(),
                    vec![Call::New {
                        ty: TARGET,
                        mime_types: Some(vec!["text/plain".into(), "text/html".into()]),
                    }]
                );
                let messages = clip.client.messages();
                let events = events_in(&messages, device);
                let offer = offer_of(&P, &events).expect("an offer");
                assert_eq!(
                    events,
                    vec![(P.data_offer, vec![offer]), (P.selection, vec![offer])]
                );
                assert_eq!(
                    mime_types(&events_in(&messages, offer)),
                    vec!["text/plain", "text/html"]
                );
            }

            #[test]
            fn setting_no_source_clears_the_selection() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();

                clip.set(&P, device, 0);

                assert_eq!(
                    clip.client.selection_calls().last(),
                    Some(&Call::New {
                        ty: TARGET,
                        mime_types: None
                    })
                );
                assert_eq!(clip.events(device), vec![(P.selection, vec![0])]);
            }

            #[test]
            fn a_client_without_the_focus_cannot_set_the_selection() {
                let mut clip = Clip::new();
                let device = clip.device(&P);
                let source = clip.source(&P, &["text/plain"]);
                clip.client.messages();

                clip.set(&P, device, source);

                assert!(clip.client.selection_calls().is_empty());
                assert_eq!(clip.events(device), vec![]);
            }

            #[test]
            fn a_new_selection_cancels_the_source_of_the_old_one() {
                let (mut clip, device) = with_device();
                let first = clip.source(&P, &["text/plain"]);
                let second = clip.source(&P, &["text/html"]);
                clip.set(&P, device, first);
                clip.client.messages();

                clip.set(&P, device, second);

                assert_eq!(clip.events(first), vec![(P.cancelled, vec![])]);
                assert_eq!(clip.events(second), vec![]);
            }

            #[test]
            fn receiving_asks_the_source_that_set_the_selection_to_send_it() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                let offer = offer_of(&P, &events_in(&clip.client.messages(), device)).unwrap();

                let _read = clip.receive(&P, offer, "text/plain");

                let events = clip.events(source);
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].0, P.send);
                assert_eq!(string_of(&events[0].1), "text/plain");
            }

            #[test]
            fn receiving_a_type_the_source_does_not_offer_asks_for_nothing() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                let offer = offer_of(&P, &events_in(&clip.client.messages(), device)).unwrap();

                let _read = clip.receive(&P, offer, "image/png");

                assert_eq!(clip.events(source), vec![]);
            }

            #[test]
            fn a_device_made_after_the_selection_waits_for_the_next_one() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();

                let late = clip.device(&P);
                assert_eq!(clip.events(late), vec![]);

                clip.client.compositor_sets(TARGET, &["text/html"]);
                let messages = clip.client.messages();
                assert_eq!(events_in(&messages, late).len(), 2);
                assert_eq!(events_in(&messages, device).len(), 2);
            }

            #[test]
            fn destroying_the_source_that_is_the_selection_clears_it() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();

                clip.client.send(source, SOURCE_DESTROY, &[]);

                assert_eq!(clip.events(device), vec![(P.selection, vec![0])]);
            }

            #[test]
            fn a_device_that_was_destroyed_gets_no_more_selections() {
                let (mut clip, device) = with_device();
                let other = clip.device(&P);
                clip.client.send(device, P.device_destroy, &[]);
                let source = clip.source(&P, &["text/plain"]);
                clip.client.messages();

                clip.set(&P, other, source);

                let messages = clip.client.messages();
                assert_eq!(events_in(&messages, device), vec![]);
                assert_eq!(events_in(&messages, other).len(), 2);
            }
        }
    };
}

focused_tests!(clipboard, DATA_DEVICE, SelectionTarget::Clipboard);
focused_tests!(primary, PRIMARY, SelectionTarget::Primary);
