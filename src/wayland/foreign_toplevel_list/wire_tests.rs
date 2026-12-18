// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `ext_foreign_toplevel_list_v1` through a fake client

use crate::wayland::{
    fuzz::client::FuzzClient,
    wire::{events_in, string_of},
};

const LIST_STOP: u16 = 0;
const LIST_DESTROY: u16 = 1;
const HANDLE_DESTROY: u16 = 0;
const TOPLEVEL: u16 = 0;
const FINISHED: u16 = 1;
const CLOSED: u16 = 0;
const DONE: u16 = 1;
const TITLE: u16 = 2;
const APP_ID: u16 = 3;
const IDENTIFIER: u16 = 4;

fn texts(events: &[(u16, Vec<u32>)]) -> Vec<(u16, String)> {
    events
        .iter()
        .filter(|(opcode, _)| matches!(*opcode, TITLE | APP_ID | IDENTIFIER))
        .map(|(opcode, words)| (*opcode, string_of(words)))
        .collect()
}

struct Listed {
    client: FuzzClient,
    list: u32,
}

impl Listed {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let list = client.objects_of("ext_foreign_toplevel_list_v1")[0];
        client.messages();
        Self { client, list }
    }

    /// The handle ids the list announced
    fn announced(&mut self) -> Vec<(u32, Vec<(u16, Vec<u32>)>)> {
        let messages = self.client.messages();
        events_in(&messages, self.list)
            .into_iter()
            .filter(|(opcode, _)| *opcode == TOPLEVEL)
            .map(|(_, words)| (words[0], events_in(&messages, words[0])))
            .collect()
    }
}

#[test]
fn a_toplevel_is_announced_with_its_title_app_id_and_identifier() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("Terminal", "foot");
    let announced = listed.announced();
    assert_eq!(announced.len(), 1);
    let events = &announced[0].1;
    assert_eq!(
        texts(events),
        vec![
            (IDENTIFIER, handle.identifier()),
            (TITLE, "Terminal".to_string()),
            (APP_ID, "foot".to_string())
        ]
    );
    assert_eq!(events.last().map(|(opcode, _)| *opcode), Some(DONE));
    assert_eq!(handle.identifier().len(), 32);
}

#[test]
fn a_client_that_binds_later_is_told_of_the_open_toplevels_only() {
    let mut listed = Listed::new();
    let open = listed.client.list_toplevel("open", "a");
    let closed = listed.client.list_toplevel("closed", "b");
    listed.client.unlist_toplevel(&closed);
    listed.client.messages();

    let late = listed.client.bind_global_at("ext_foreign_toplevel_list_v1", 1);
    let messages = listed.client.messages();
    let announced: Vec<u32> = events_in(&messages, late)
        .into_iter()
        .filter(|(opcode, _)| *opcode == TOPLEVEL)
        .map(|(_, words)| words[0])
        .collect();
    assert_eq!(announced.len(), 1);
    assert_eq!(texts(&events_in(&messages, announced[0]))[0].1, open.identifier());
}

#[test]
fn a_title_that_changes_is_sent_once_and_finished_with_done() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("old", "app");
    let id = listed.announced()[0].0;

    handle.send_title("new");
    handle.send_title("new");
    handle.send_app_id("other");
    handle.send_app_id("other");
    handle.send_done();
    let events = events_in(&listed.client.messages(), id);
    assert_eq!(
        texts(&events),
        vec![(TITLE, "new".to_string()), (APP_ID, "other".to_string())]
    );
    assert_eq!(events.last().map(|(opcode, _)| *opcode), Some(DONE));
    assert_eq!(handle.title(), "new");
    assert_eq!(handle.app_id(), "other");
}

#[test]
fn removing_a_toplevel_closes_it_for_the_client() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("t", "a");
    let id = listed.announced()[0].0;

    listed.client.unlist_toplevel(&handle);
    assert!(handle.is_closed());
    assert_eq!(events_in(&listed.client.messages(), id), vec![(CLOSED, vec![])]);
    handle.send_title("after");
    assert!(events_in(&listed.client.messages(), id).is_empty());
}

#[test]
fn a_toplevel_listed_after_the_stop_is_not_announced_and_the_list_finishes() {
    let mut listed = Listed::new();
    listed.client.send(listed.list, LIST_STOP, &[]);
    let messages = listed.client.messages();
    assert_eq!(events_in(&messages, listed.list), vec![(FINISHED, vec![])]);

    listed.client.list_toplevel("later", "a");
    assert!(listed.announced().is_empty());
    assert!(listed.client.protocol_error().is_none());
}

#[test]
fn the_handle_and_the_list_can_be_destroyed() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("u", "b");
    let id = listed.announced()[0].0;
    listed.client.send(id, HANDLE_DESTROY, &[]);
    listed.client.send(listed.list, LIST_DESTROY, &[]);
    listed.client.messages();
    handle.send_title("quiet");
    assert!(listed.client.protocol_error().is_none());
    assert!(handle.resources().is_empty());
}

#[test]
fn a_handle_knows_its_resources() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("t", "a");
    listed.client.messages();
    assert_eq!(handle.resources().len(), 1);
    let resource = handle.resources()[0].clone();
    assert!(
        super::ForeignToplevelHandle::from_resource(&resource)
            .unwrap()
            .matches(&handle)
    );
}

#[test]
fn the_resources_of_a_client_are_the_ones_it_was_given() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("t", "a");
    listed.client.messages();
    let client = listed.client.server_client();
    assert_eq!(handle.resources_for_client(&client).len(), 1);
    assert_eq!(handle.resources_for_client(&client), handle.resources());
}

#[test]
fn two_handles_match_when_they_are_the_same_toplevel_or_share_an_identifier() {
    let mut listed = Listed::new();
    let first = listed.client.list_toplevel("a", "a");
    let second = listed.client.list_toplevel("b", "b");
    assert!(first.matches(&first.clone()));
    assert!(!first.matches(&second));
    assert!(!second.matches(&first));
}

#[test]
fn a_handle_keeps_user_data() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("a", "a");
    handle.user_data().insert_if_missing(|| 7u32);
    assert_eq!(handle.user_data().get::<u32>(), Some(&7));
}

#[test]
fn a_destroyed_handle_is_no_longer_a_resource_of_the_toplevel() {
    let mut listed = Listed::new();
    let handle = listed.client.list_toplevel("a", "a");
    let other = listed.client.list_toplevel("b", "b");
    let announced = listed.announced();
    listed.client.send(announced[0].0, HANDLE_DESTROY, &[]);
    listed.client.messages();
    assert!(handle.resources().is_empty());
    assert_eq!(other.resources().len(), 1);
}
