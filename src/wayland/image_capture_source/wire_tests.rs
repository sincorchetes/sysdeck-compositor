// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The image capture source managers through a fake client

use std::collections::HashSet;

use wayland_protocols::ext::image_capture_source::v1::server::ext_image_capture_source_v1::ExtImageCaptureSourceV1;

use super::ImageCaptureSource;
use crate::wayland::{
    fuzz::{SourceMade, client::FuzzClient},
    wire::events_in,
};

const CREATE_SOURCE: u16 = 0;
const MANAGER_DESTROY: u16 = 1;
const SOURCE_DESTROY: u16 = 0;
const TOPLEVEL: u16 = 0;

fn output_manager(client: &FuzzClient) -> u32 {
    client.objects_of("ext_output_image_capture_source_manager_v1")[0]
}

fn toplevel_manager(client: &FuzzClient) -> u32 {
    client.objects_of("ext_foreign_toplevel_image_capture_source_manager_v1")[0]
}

fn source_of_output(client: &mut FuzzClient) -> u32 {
    let output = client.objects_of("wl_output")[0];
    let manager = output_manager(client);
    let source = client.make(manager, CREATE_SOURCE, &[], &[output]);
    client.messages();
    source
}

/// A toplevel the compositor lists, and the id the client has for its handle
fn listed_toplevel(
    client: &mut FuzzClient,
    title: &str,
) -> (crate::wayland::foreign_toplevel_list::ForeignToplevelHandle, u32) {
    let list = client.objects_of("ext_foreign_toplevel_list_v1")[0];
    let handle = client.list_toplevel(title, "app");
    let messages = client.messages();
    let id = events_in(&messages, list)
        .into_iter()
        .find(|(opcode, _)| *opcode == TOPLEVEL)
        .expect("a toplevel")
        .1[0];
    (handle, id)
}

#[test]
fn a_source_of_an_output_is_told_to_the_compositor_with_the_output() {
    let mut client = FuzzClient::new();
    client.messages();
    let source = source_of_output(&mut client);
    let made = client.capture_sources();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].1, SourceMade::Output("fuzz-0".to_string()));
    assert!(made[0].0.alive());
    assert!(client.protocol_error().is_none());
    assert!(client.has_object::<ExtImageCaptureSourceV1>(source));
}

#[test]
fn a_source_of_a_toplevel_is_told_to_the_compositor_with_the_toplevel() {
    let mut client = FuzzClient::new();
    client.messages();
    let (handle, id) = listed_toplevel(&mut client, "window");
    let manager = toplevel_manager(&client);
    client.make(manager, CREATE_SOURCE, &[], &[id]);
    client.messages();
    let made = client.capture_sources();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].1, SourceMade::Toplevel(handle.identifier()));
    assert!(client.protocol_error().is_none());
}

#[test]
fn every_source_is_a_source_of_its_own() {
    let mut client = FuzzClient::new();
    client.messages();
    source_of_output(&mut client);
    source_of_output(&mut client);
    let made = client.capture_sources();
    assert_eq!(made.len(), 2);
    assert_ne!(made[0].0, made[1].0);
    assert_ne!(made[0].0.id(), made[1].0.id());
    assert_eq!(made[0].0, made[0].0.clone());
}

#[test]
fn destroying_the_source_tells_the_compositor_and_marks_it_dead() {
    let mut client = FuzzClient::new();
    client.messages();
    let source = source_of_output(&mut client);
    let made = client.capture_sources()[0].0.clone();
    assert!(client.capture_sources_destroyed().is_empty());

    client.send(source, SOURCE_DESTROY, &[]);
    client.messages();
    assert!(!made.alive());
    assert_eq!(client.capture_sources_destroyed(), vec![made.id()]);
    assert!(client.protocol_error().is_none());
}

#[test]
fn a_source_outlives_the_manager_that_made_it() {
    let mut client = FuzzClient::new();
    client.messages();
    let source = source_of_output(&mut client);
    let manager = output_manager(&client);
    client.send(manager, MANAGER_DESTROY, &[]);
    client.send(source, SOURCE_DESTROY, &[]);
    client.messages();
    assert!(client.protocol_error().is_none());
    assert_eq!(client.capture_sources_destroyed().len(), 1);
}

#[test]
fn the_toplevel_manager_can_be_destroyed_too() {
    let mut client = FuzzClient::new();
    client.messages();
    let manager = toplevel_manager(&client);
    client.send(manager, MANAGER_DESTROY, &[]);
    assert!(client.protocol_error().is_none());
}

#[test]
fn the_source_of_a_resource_is_the_one_it_was_made_with() {
    let mut client = FuzzClient::new();
    client.messages();
    let source = source_of_output(&mut client);
    let resource = client.resource::<ExtImageCaptureSourceV1>(source);
    let found = ImageCaptureSource::from_resource(&resource).expect("the source");
    assert_eq!(found, client.capture_sources()[0].0);
}

#[test]
fn a_source_keeps_data_and_instances_and_has_a_weak_handle() {
    let source = ImageCaptureSource::new();
    assert!(source.alive());
    source.user_data().insert_if_missing(|| 5u8);
    assert_eq!(source.user_data().get::<u8>(), Some(&5));

    let weak = source.downgrade();
    assert_eq!(weak.upgrade(), Some(source.clone()));
    source.mark_destroyed();
    assert!(!source.alive());
    drop(source);
    assert!(weak.upgrade().is_none());
}

// `ImageCaptureSource` has an atomic (`alive`) inside, but its `Hash` and `Eq` look only at `id`, a plain
// number that is set when the source is made: the key cannot move in the set.
#[allow(clippy::mutable_key_type)]
#[test]
fn sources_are_told_apart_by_their_ids_in_a_set() {
    let first = ImageCaptureSource::new();
    let second = ImageCaptureSource::new();
    assert_ne!(first.id(), second.id());
    assert!(first.id() > 1 || second.id() > 1);
    let set: HashSet<ImageCaptureSource> = [first.clone(), second.clone(), first.clone()]
        .into_iter()
        .collect();
    assert_eq!(set.len(), 2);
    assert!(set.contains(&first));
    assert!(set.contains(&second));
}
