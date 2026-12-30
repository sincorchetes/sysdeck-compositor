// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The corners of the selection protocols: who is told what, and what is not changed by a repeat

use super::{focused::offer_of, *};
use crate::{
    input::dnd::DndAction,
    wayland::{
        fuzz::selection::Call,
        selection::{SelectionTarget, data_device::default_action_chooser, mime::MAX_MIME_TYPES},
    },
};
use wayland_server::protocol::wl_data_device_manager::DndAction as WlDndAction;

const MANAGER_DESTROY: u16 = 2;

macro_rules! edge_tests {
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
            fn setting_the_same_source_again_changes_nothing() {
                let (mut clip, device) = with_device();
                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                clip.client.messages();

                clip.set(&P, device, source);

                let messages = clip.client.messages();
                assert_eq!(events_in(&messages, source), vec![]);
                assert_eq!(events_in(&messages, device), vec![]);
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
            fn a_source_keeps_each_mime_type_once_and_no_more_than_the_cap() {
                let (mut clip, device) = with_device();
                let distinct: Vec<String> = (0..MAX_MIME_TYPES + 50)
                    .map(|n| format!("application/x-{n}"))
                    .collect();
                let mut offered: Vec<&str> = distinct.iter().map(String::as_str).collect();
                offered.insert(1, &distinct[0]);
                let source = clip.source(&P, &offered);

                clip.set(&P, device, source);

                let kept = distinct[..MAX_MIME_TYPES].to_vec();
                assert_eq!(
                    clip.client.selection_calls(),
                    vec![Call::New {
                        ty: TARGET,
                        mime_types: Some(kept.clone())
                    }]
                );
                let messages = clip.client.messages();
                let offer = offer_of(&P, &events_in(&messages, device)).expect("an offer");
                assert_eq!(mime_types(&events_in(&messages, offer)), kept);
            }

            #[test]
            fn the_compositor_knows_whether_its_own_selection_is_set() {
                let (mut clip, device) = with_device();
                assert!(!clip.client.compositor_selection_is_set(TARGET));

                clip.client.compositor_sets(TARGET, &["text/plain"]);
                assert!(clip.client.compositor_selection_is_set(TARGET));

                let source = clip.source(&P, &["text/plain"]);
                clip.set(&P, device, source);
                assert!(!clip.client.compositor_selection_is_set(TARGET));
            }
        }
    };
}

edge_tests!(clipboard, DATA_DEVICE, SelectionTarget::Clipboard);
edge_tests!(primary, PRIMARY, SelectionTarget::Primary);

#[test]
fn a_data_control_device_of_version_one_gets_no_primary_selection() {
    let mut clip = Clip::new();
    clip.client.focus_selection();
    let manager = clip.client.bind_global_at("zwlr_data_control_manager_v1", 1);
    let seat = clip.seat();
    let old = clip.client.make(manager, WLR.get_device, &[], &[seat]);
    let new = clip.device(&WLR);
    clip.client.messages();

    clip.client
        .compositor_sets(SelectionTarget::Primary, &["text/plain"]);

    let messages = clip.client.messages();
    assert_eq!(events_in(&messages, old), vec![]);
    assert_eq!(events_in(&messages, new).len(), 2);
}

#[test]
fn managers_can_be_destroyed_without_harm() {
    for protocol in [&PRIMARY, &WLR, &EXT] {
        let mut clip = Clip::new();
        let manager = clip.client.objects_of(protocol.manager)[0];

        clip.client.send(manager, MANAGER_DESTROY, &[]);

        assert_eq!(clip.client.protocol_error(), None, "{}", protocol.manager);
        assert!(clip.client.objects_of(protocol.manager).is_empty());
    }
}

#[test]
fn the_default_chooser_prefers_the_action_the_target_asks_for() {
    let both = WlDndAction::Copy | WlDndAction::Move;
    assert_eq!(default_action_chooser(both, WlDndAction::Move), WlDndAction::Move);
    assert_eq!(default_action_chooser(both, WlDndAction::Copy), WlDndAction::Copy);
}

#[test]
fn the_default_chooser_falls_back_to_ask_then_copy_then_move() {
    let all = WlDndAction::Ask | WlDndAction::Copy | WlDndAction::Move;
    assert_eq!(default_action_chooser(all, WlDndAction::None), WlDndAction::Ask);
    let copy_move = WlDndAction::Copy | WlDndAction::Move;
    assert_eq!(
        default_action_chooser(copy_move, WlDndAction::None),
        WlDndAction::Copy
    );
    assert_eq!(
        default_action_chooser(WlDndAction::Move, WlDndAction::None),
        WlDndAction::Move
    );
    assert_eq!(
        default_action_chooser(WlDndAction::empty(), WlDndAction::None),
        WlDndAction::empty()
    );
}

#[test]
fn an_action_the_source_does_not_allow_is_not_chosen_even_if_the_target_asks() {
    assert_eq!(
        default_action_chooser(WlDndAction::Copy, WlDndAction::Move),
        WlDndAction::Copy
    );
}

#[test]
fn every_action_of_the_input_side_has_its_wire_form() {
    assert_eq!(WlDndAction::from(DndAction::Ask), WlDndAction::Ask);
    assert_eq!(WlDndAction::from(DndAction::Copy), WlDndAction::Copy);
    assert_eq!(WlDndAction::from(DndAction::Move), WlDndAction::Move);
    assert_eq!(WlDndAction::from(DndAction::None), WlDndAction::None);
}
