// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The handles of the exports are found by key: many exports of one toplevel, and imports that name them

use super::wire_tests::{Foreign, IMPORTED_DESTROYED, SET_PARENT_OF};
use crate::wayland::{test_support::within_a_few_seconds, wire::events_in};

/// Enough exports that a scan of all of them on each import takes far longer than the time limit
const MANY: usize = 25_000;
/// How many requests go before the events they caused are read, so the socket never fills up
const DRAIN_EVERY: usize = 50;
const UNKNOWN_HANDLE: &str = "NoSuchHandleNoSuchHandleNoSuchHa";

#[test]
fn every_export_of_one_toplevel_has_a_handle_that_its_imports_can_use() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let children = [(); 3].map(|_| foreign.client.new_toplevel_window());
    let handles = [(); 3].map(|_| {
        let exported = foreign.export(parent.0);
        foreign.handle_of(exported)
    });

    for (handle, child) in handles.iter().zip(children) {
        let imported = foreign.import(handle);
        foreign.client.send(imported, SET_PARENT_OF, &[child.0]);
        assert!(events_in(&foreign.client.messages(), imported).is_empty());
        assert_eq!(foreign.parent_of(child), Some(parent.0));
    }
    assert_eq!(foreign.client.protocol_error(), None);
}

#[test]
fn an_import_of_an_unknown_handle_is_destroyed_and_parents_nothing() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let child = foreign.client.new_toplevel_window();
    let exported = foreign.export(parent.0);
    foreign.handle_of(exported);

    let imported = foreign.import(UNKNOWN_HANDLE);
    foreign.client.send(imported, SET_PARENT_OF, &[child.0]);

    assert_eq!(
        events_in(&foreign.client.messages(), imported),
        vec![(IMPORTED_DESTROYED, vec![])]
    );
    assert_eq!(foreign.parent_of(child), None);
    assert_eq!(foreign.client.protocol_error(), None);
}

/// Exports one toplevel `MANY` times, then imports an unknown handle `MANY` times; gives the imports that were destroyed
fn import_against_many_exports() -> usize {
    let mut foreign = Foreign::new();
    let window = foreign.client.new_toplevel_window();
    for done in 1..=MANY {
        foreign.export(window.0);
        if done % DRAIN_EVERY == 0 {
            foreign.client.messages();
        }
    }
    assert_eq!(foreign.client.objects_of("zxdg_exported_v2").len(), MANY);

    let mut destroyed = 0;
    let mut imports = Vec::with_capacity(DRAIN_EVERY);
    for done in 1..=MANY {
        imports.push(foreign.import(UNKNOWN_HANDLE));
        if done % DRAIN_EVERY == 0 {
            let messages = foreign.client.messages();
            destroyed += imports
                .drain(..)
                .filter(|imported| events_in(&messages, *imported) == vec![(IMPORTED_DESTROYED, vec![])])
                .count();
        }
    }
    destroyed
}

#[test]
fn imports_do_not_get_slower_with_the_number_of_exports() {
    assert_eq!(within_a_few_seconds(import_against_many_exports), Some(MANY));
}
