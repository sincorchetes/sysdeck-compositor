// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The data control protocols (wlr and ext): a clipboard manager that needs no focus

use super::{focused::offer_of, *};
use crate::wayland::{fuzz::selection::Call, selection::SelectionTarget};

const SET_PRIMARY_SELECTION: u16 = 2;
const PRIMARY_SELECTION_EVENT: u16 = 3;
const USED_SOURCE: u32 = 1;

macro_rules! data_control_tests {
    ($name:ident, $protocol:expr) => {
        mod $name {
            use super::*;

            const P: Protocol = $protocol;

            fn with_device() -> (Clip, u32) {
                let mut clip = Clip::new();
                let device = clip.device(&P);
                clip.client.messages();
                (clip, device)
            }

            #[test]
            fn a_manager_sets_the_clipboard_without_the_focus() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);

                clip.set(&P, device, source);

                assert_eq!(
                    clip.client.selection_calls(),
                    vec![Call::New {
                        ty: SelectionTarget::Clipboard,
                        mime_types: Some(vec!["text/plain".into()]),
                    }]
                );
                let events = clip.events(device);
                let offer = offer_of(&P, &events).expect("an offer");
                assert_eq!(
                    events,
                    vec![(P.data_offer, vec![offer]), (P.selection, vec![offer])]
                );
            }

            #[test]
            fn a_manager_sets_the_primary_selection_apart_from_the_clipboard() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);

                clip.client.send(device, SET_PRIMARY_SELECTION, &[source]);

                assert_eq!(
                    clip.client.selection_calls(),
                    vec![Call::New {
                        ty: SelectionTarget::Primary,
                        mime_types: Some(vec!["text/plain".into()]),
                    }]
                );
                let events = clip.events(device);
                let offer = offer_of(&P, &events).expect("an offer");
                assert_eq!(
                    events,
                    vec![
                        (P.data_offer, vec![offer]),
                        (PRIMARY_SELECTION_EVENT, vec![offer])
                    ]
                );
            }

            #[test]
            fn a_manager_clears_the_clipboard_and_the_primary_selection() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                let other = clip.source(&P, &["text/plain"]);
                clip.client.send(device, SET_PRIMARY_SELECTION, &[other]);
                clip.client.messages();

                clip.set(&P, device, 0);
                clip.client.send(device, SET_PRIMARY_SELECTION, &[0]);

                assert_eq!(
                    clip.events(device),
                    vec![(P.selection, vec![0]), (PRIMARY_SELECTION_EVENT, vec![0])]
                );
                let calls = clip.client.selection_calls();
                assert_eq!(
                    calls[2..],
                    [
                        Call::New {
                            ty: SelectionTarget::Clipboard,
                            mime_types: None
                        },
                        Call::New {
                            ty: SelectionTarget::Primary,
                            mime_types: None
                        },
                    ]
                );
            }

            #[test]
            fn a_source_can_be_used_once() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();

                clip.set(&P, device, source);

                assert_eq!(clip.client.protocol_error(), Some((device, USED_SOURCE)));
            }

            #[test]
            fn destroying_the_source_clears_the_selection_it_set() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();

                clip.client.send(source, SOURCE_DESTROY, &[]);

                assert_eq!(clip.events(device), vec![(P.selection, vec![0])]);
            }

            #[test]
            fn destroying_the_source_of_the_primary_selection_clears_it() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.client.send(device, SET_PRIMARY_SELECTION, &[source]);
                clip.client.messages();

                clip.client.send(source, SOURCE_DESTROY, &[]);

                assert_eq!(
                    clip.events(device),
                    vec![(PRIMARY_SELECTION_EVENT, vec![0])]
                );
            }

            #[test]
            fn destroying_a_source_that_is_not_the_selection_clears_nothing() {
                let (mut clip, device) = with_device();
                let first = clip.source(&P, &["text/plain"]);
                let second = clip.source(&P, &["text/html"]);
                clip.set(&P, device, first);
                clip.set(&P, device, second);
                clip.client.messages();

                clip.client.send(first, SOURCE_DESTROY, &[]);

                assert_eq!(clip.events(device), vec![]);
            }

            #[test]
            fn a_manager_reads_what_a_client_with_the_focus_copied() {
                let mut clip = Clip::new();
                clip.client.focus_selection();
                let manager = clip.device(&P);
                let device = clip.device(&DATA_DEVICE);
                let source = clip.source(&DATA_DEVICE, &["text/plain"]);
                clip.client.messages();

                clip.set(&DATA_DEVICE, device, source);

                let events = clip.events(manager);
                let offer = offer_of(&P, &events).expect("an offer");
                assert_eq!(events.last(), Some(&(P.selection, vec![offer])));
            }

            #[test]
            fn a_device_made_after_the_selection_gets_it_at_once() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();

                let late = clip.device(&P);

                let messages = clip.client.messages();
                let events = events_in(&messages, late);
                let offer = offer_of(&P, &events).expect("an offer");
                assert!(events.contains(&(P.selection, vec![offer])));
                assert_eq!(events.last(), Some(&(PRIMARY_SELECTION_EVENT, vec![0])));
                assert_eq!(mime_types(&events_in(&messages, offer)), vec!["text/plain"]);
            }

            #[test]
            fn a_destroyed_device_gets_no_more_selections() {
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

data_control_tests!(wlr, WLR);
data_control_tests!(ext, EXT);
