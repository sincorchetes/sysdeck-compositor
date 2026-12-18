// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The compositor sets, clears and reads the clipboard or the primary selection of the client with the focus

use std::io::Read;

use super::{focused::offer_of, *};
use crate::wayland::{
    fuzz::selection::{COMPOSITOR_DATA, Call},
    selection::SelectionTarget,
    wire::string_of,
};

macro_rules! compositor_tests {
    ($name:ident, $protocol:expr, $target:expr) => {
        mod $name {
            use super::*;

            const P: Protocol = $protocol;
            const TARGET: SelectionTarget = $target;

            fn with_device() -> (Clip, u32) {
                let mut clip = Clip::new();
                clip.client.focus_selection();
                let device = clip.device(&P);
                clip.client.messages();
                (clip, device)
            }

            #[test]
            fn a_selection_of_the_compositor_is_offered_to_the_client_with_the_focus() {
                let (mut clip, device) = with_device();

                clip.client
                    .compositor_sets(TARGET, &["text/plain", "text/uri-list"]);

                let messages = clip.client.messages();
                let events = events_in(&messages, device);
                let offer = offer_of(&P, &events).expect("an offer");
                assert_eq!(
                    events,
                    vec![(P.data_offer, vec![offer]), (P.selection, vec![offer])]
                );
                assert_eq!(
                    mime_types(&events_in(&messages, offer)),
                    vec!["text/plain", "text/uri-list"]
                );
                assert!(clip.client.selection_calls().is_empty());
            }

            #[test]
            fn a_client_reads_the_selection_of_the_compositor_through_the_compositor() {
                let (mut clip, device) = with_device();
                clip.client.compositor_sets(TARGET, &["text/plain"]);
                let offer = offer_of(&P, &events_in(&clip.client.messages(), device)).unwrap();

                let mut read = clip.receive(&P, offer, "text/plain");

                clip.client.messages();
                assert_eq!(
                    clip.client.selection_calls(),
                    vec![Call::Send {
                        ty: TARGET,
                        mime_type: "text/plain".into()
                    }]
                );
                let mut data = Vec::new();
                read.read_to_end(&mut data).unwrap();
                assert_eq!(data, COMPOSITOR_DATA);
            }

            #[test]
            fn the_compositor_clears_the_selection() {
                let (mut clip, device) = with_device();
                clip.client.compositor_sets(TARGET, &["text/plain"]);
                clip.client.messages();

                clip.client.compositor_clears(TARGET);

                assert_eq!(clip.events(device), vec![(P.selection, vec![0])]);
            }

            #[test]
            fn there_is_nothing_for_the_compositor_to_read_without_a_selection() {
                let (mut clip, _) = with_device();
                let (_, write) = pipe();

                assert_eq!(
                    clip.client.compositor_reads(TARGET, "text/plain", write),
                    Err("NoSelection".to_owned())
                );
            }

            #[test]
            fn the_compositor_cannot_read_its_own_selection_from_a_client() {
                let (mut clip, _) = with_device();
                clip.client.compositor_sets(TARGET, &["text/plain"]);
                let (_, write) = pipe();
                let (_, other) = pipe();

                assert_eq!(
                    clip.client.compositor_reads(TARGET, "text/plain", write),
                    Err("ServerSideSelection".to_owned())
                );
                assert_eq!(
                    clip.client.compositor_reads(TARGET, "image/png", other),
                    Err("InvalidMimetype".to_owned())
                );
            }

            #[test]
            fn the_compositor_reads_the_selection_of_a_client_by_asking_its_source() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();
                let (_, write) = pipe();
                let (_, other) = pipe();

                assert_eq!(
                    clip.client.compositor_reads(TARGET, "image/png", other),
                    Err("InvalidMimetype".to_owned())
                );
                assert_eq!(
                    clip.client.compositor_reads(TARGET, "text/plain", write),
                    Ok(())
                );

                let events = clip.events(source);
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].0, P.send);
                assert_eq!(string_of(&events[0].1), "text/plain");
            }

            #[test]
            fn a_client_that_gets_the_focus_is_offered_the_selection() {
                let mut clip = Clip::new();
                let device = clip.device(&P);
                clip.client.compositor_sets(TARGET, &["text/plain"]);
                clip.client.messages();

                clip.client.focus_selection();

                let events = clip.events(device);
                let offer = offer_of(&P, &events).expect("an offer");
                assert_eq!(events.last(), Some(&(P.selection, vec![offer])));
            }

            #[test]
            fn a_client_that_loses_the_focus_gets_no_more_selections() {
                let (mut clip, device) = with_device();
                clip.client.unfocus_selection();
                clip.client.messages();

                clip.client.compositor_sets(TARGET, &["text/plain"]);

                assert_eq!(clip.events(device), vec![]);
            }
        }
    };
}

compositor_tests!(clipboard, DATA_DEVICE, SelectionTarget::Clipboard);
compositor_tests!(primary, PRIMARY, SelectionTarget::Primary);
